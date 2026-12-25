use x11rb::{
    connection::Connection,
    errors::ConnectionError,
    protocol::xproto::{
        self, AtomEnum, ConfigWindow, ConfigureRequestEvent, ConfigureWindowAux,
        ConnectionExt as _, EventMask, PropMode, StackMode, Window,
    },
    wrapper::ConnectionExt as _,
};

const NOT_OPENED_BY_THE_USER: u32 = 0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct FrontWindow(Option<Window>);

impl FrontWindow {
    pub(crate) fn came_forward(&mut self, window: Window) {
        self.0 = Some(window);
    }

    pub(crate) fn closed(&mut self, window: Window) {
        self.0.take_if(|front| *front == window);
    }

    pub(crate) fn opening(
        &mut self,
        window: Window,
        opening: Opening,
        is_minimized: impl Fn(Window) -> bool,
    ) -> Option<UnfocusedOpen> {
        if opening.popup {
            return None;
        }
        if opening.focus {
            if !opening.floating {
                self.came_forward(window);
            }
            return None;
        }
        Some(UnfocusedOpen {
            below: self
                .0
                .filter(|&front| !opening.floating && !is_minimized(front)),
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Opening {
    pub(crate) focus: bool,
    pub(crate) popup: bool,
    pub(crate) floating: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct UnfocusedOpen {
    below: Option<Window>,
}

impl UnfocusedOpen {
    pub(crate) fn before_map(
        self,
        xcb: &impl Connection,
        window: Window,
        user_time: xproto::Atom,
    ) -> Result<(), ConnectionError> {
        xcb.change_property32(
            PropMode::REPLACE,
            window,
            user_time,
            AtomEnum::CARDINAL,
            &[NOT_OPENED_BY_THE_USER],
        )?
        .ignore_error();
        if let Some(sibling) = self.below {
            xcb.configure_window(
                window,
                &ConfigureWindowAux::new()
                    .sibling(sibling)
                    .stack_mode(StackMode::BELOW),
            )?
            .ignore_error();
        }
        Ok(())
    }

    pub(crate) fn after_map(
        self,
        xcb: &impl Connection,
        window: Window,
        root: Window,
    ) -> Result<(), ConnectionError> {
        let Some(sibling) = self.below else {
            return Ok(());
        };
        xcb.send_event(
            false,
            root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            restack_below(window, sibling, root),
        )?
        .ignore_error();
        Ok(())
    }
}

fn restack_below(window: Window, sibling: Window, root: Window) -> ConfigureRequestEvent {
    ConfigureRequestEvent {
        response_type: xproto::CONFIGURE_REQUEST_EVENT,
        stack_mode: StackMode::BELOW,
        sequence: 0,
        parent: root,
        window,
        sibling,
        x: 0,
        y: 0,
        width: 0,
        height: 0,
        border_width: 0,
        value_mask: ConfigWindow::SIBLING | ConfigWindow::STACK_MODE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Context as _;
    use std::{
        io::{BufRead, BufReader},
        process::{Command, Stdio},
    };
    use x11rb::{
        protocol::{Event, xproto::CreateWindowAux},
        rust_connection::RustConnection,
    };

    const BROWSER: Opening = Opening {
        focus: true,
        popup: false,
        floating: false,
    };
    const UNFOCUSED: Opening = Opening {
        focus: false,
        ..BROWSER
    };

    fn shown(_: Window) -> bool {
        false
    }

    fn below(sibling: Option<Window>) -> Option<UnfocusedOpen> {
        Some(UnfocusedOpen { below: sibling })
    }

    #[test]
    fn windows_restored_without_focus_open_below_the_one_that_asked_for_it() {
        let mut front = FrontWindow::default();
        assert_eq!(front.opening(1, BROWSER, shown), None);
        assert_eq!(front.opening(2, UNFOCUSED, shown), below(Some(1)));
        assert_eq!(front.opening(3, UNFOCUSED, shown), below(Some(1)));
    }

    #[test]
    fn an_unfocused_window_opens_below_the_window_used_last() {
        let mut front = FrontWindow::default();
        front.opening(1, BROWSER, shown);
        front.opening(2, BROWSER, shown);
        assert_eq!(front.opening(3, UNFOCUSED, shown), below(Some(2)));
        front.came_forward(1);
        assert_eq!(front.opening(4, UNFOCUSED, shown), below(Some(1)));
    }

    #[test]
    fn an_unfocused_window_has_nothing_to_open_below_once_the_front_one_is_gone() {
        let mut front = FrontWindow::default();
        assert_eq!(front.opening(1, UNFOCUSED, shown), below(None));
        front.opening(2, BROWSER, shown);
        assert_eq!(front.opening(3, UNFOCUSED, |w| w == 2), below(None));
        front.closed(1);
        assert_eq!(front.opening(4, UNFOCUSED, shown), below(Some(2)));
        front.closed(2);
        assert_eq!(front.opening(5, UNFOCUSED, shown), below(None));
    }

    #[test]
    fn floating_windows_and_popups_never_go_below_a_browser_window_or_replace_it() {
        let mut front = FrontWindow::default();
        front.opening(1, BROWSER, shown);
        for focus in [true, false] {
            let popup = Opening {
                focus,
                popup: true,
                floating: false,
            };
            assert_eq!(front.opening(2, popup, shown), None);
        }
        let floating = Opening {
            floating: true,
            ..BROWSER
        };
        assert_eq!(front.opening(3, floating, shown), None);
        let unfocused = Opening {
            floating: true,
            ..UNFOCUSED
        };
        assert_eq!(front.opening(4, unfocused, shown), below(None));
        assert_eq!(front.opening(5, UNFOCUSED, shown), below(Some(1)));
    }

    fn window_on(xcb: &RustConnection, root: Window) -> anyhow::Result<Window> {
        let window = xcb.generate_id()?;
        xcb.create_window(
            x11rb::COPY_DEPTH_FROM_PARENT,
            window,
            root,
            0,
            0,
            100,
            100,
            0,
            xproto::WindowClass::INPUT_OUTPUT,
            x11rb::COPY_FROM_PARENT,
            &CreateWindowAux::new(),
        )?
        .check()?;
        Ok(window)
    }

    #[test]
    fn an_x_server_and_a_window_manager_are_both_told_to_keep_it_below() -> anyhow::Result<()> {
        let mut xvfb = Command::new("Xvfb")
            .args(["-displayfd", "1", "-nolisten", "tcp"])
            .args(["-screen", "0", "640x480x24"])
            .stdout(Stdio::piped())
            .spawn()?;
        let output = xvfb.stdout.take().context("Xvfb output")?;
        let _cleanup = gpui_util::defer(move || {
            let _ = xvfb.kill();
            let _ = xvfb.wait();
        });
        let number = BufReader::new(output)
            .lines()
            .next()
            .context("Xvfb display")??;
        let display = format!(":{number}");
        let (app, index) = RustConnection::connect(Some(&display))?;
        let (manager, _) = RustConnection::connect(Some(&display))?;
        let root = app.setup().roots[index].root;
        let user_time = app.intern_atom(false, b"_NET_WM_USER_TIME")?.reply()?.atom;
        let open = |window, sibling| -> anyhow::Result<()> {
            let open = UnfocusedOpen { below: sibling };
            open.before_map(&app, window, user_time)?;
            app.map_window(window)?;
            open.after_map(&app, window, root)?;
            app.get_input_focus()?.reply()?;
            Ok(())
        };

        let front = window_on(&app, root)?;
        app.map_window(front)?.check()?;
        let behind = window_on(&app, root)?;
        open(behind, Some(front))?;
        assert_eq!(app.query_tree(root)?.reply()?.children, [behind, front]);

        manager
            .change_window_attributes(
                root,
                &xproto::ChangeWindowAttributesAux::new()
                    .event_mask(EventMask::SUBSTRUCTURE_REDIRECT),
            )?
            .check()?;
        for (sibling, expected) in [
            (Some(front), &["below", "map", "below"][..]),
            (None, &["map"][..]),
        ] {
            let window = window_on(&app, root)?;
            open(window, sibling)?;
            manager.get_input_focus()?.reply()?;
            let mut asked = Vec::new();
            while let Some(event) = manager.poll_for_event()? {
                asked.push(match event {
                    Event::MapRequest(event) if event.window == window => "map",
                    Event::ConfigureRequest(event)
                        if event.window == window
                            && Some(event.sibling) == sibling
                            && event.stack_mode == StackMode::BELOW
                            && event.value_mask
                                == ConfigWindow::SIBLING | ConfigWindow::STACK_MODE =>
                    {
                        "below"
                    }
                    _ => continue,
                });
            }
            assert_eq!(asked, expected);
            let time = manager
                .get_property(false, window, user_time, AtomEnum::CARDINAL, 0, 1)?
                .reply()?;
            assert_eq!(
                time.value32().context("user time")?.collect::<Vec<_>>(),
                [0]
            );
        }
        Ok(())
    }
}
