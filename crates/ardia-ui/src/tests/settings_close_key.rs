use std::sync::Arc;

use ardia_state::settings::SettingsPatch;
use gpui::{
    KeyDownEvent, KeyUpEvent, Keystroke, PlatformInput, SharedString, TestAppContext,
    VisualTestContext, WindowHandle,
};

use super::support::{OpenWindow, open_settings, send_settings_command as send};
use crate::mock::MockUiHost;
use crate::msg::Msg;
use crate::settings::SettingsWindowView;
use crate::settings::close_key::LOST_RELEASE_TIMEOUT;
use crate::{UiHost, keybindings};

struct Desk<'a> {
    cx: &'a mut TestAppContext,
    host: Arc<MockUiHost>,
    settings: WindowHandle<SettingsWindowView>,
}

impl<'a> Desk<'a> {
    fn new(cx: &'a mut TestAppContext) -> Self {
        let (host, settings) = open_settings(cx);
        let mut desk = Desk { cx, host, settings };
        desk.enter();
        desk
    }

    fn visual(&mut self, act: impl FnOnce(&mut VisualTestContext)) {
        let mut visual = VisualTestContext::from_window(self.settings.into(), self.cx);
        act(&mut visual);
        visual.run_until_parked();
    }

    fn down(&mut self, keys: &str) {
        if self.is_open() {
            self.cx.simulate_keystrokes(self.settings.into(), keys);
        }
    }

    fn held(&mut self, keys: &'static str) {
        if !self.is_open() {
            return;
        }
        let event = PlatformInput::KeyDown(KeyDownEvent {
            keystroke: Keystroke::parse(keys).expect("a key"),
            is_held: true,
            prefer_character_input: false,
        });
        self.visual(|cx| {
            let left = cx.update(|window, cx| window.dispatch_event(event, cx).propagate);
            assert!(!left, "a repeat of {keys} types nothing");
        });
    }

    fn up(&mut self, key: &'static str) {
        let keystroke = Keystroke::parse(key).expect("a key");
        if self.is_open() {
            self.visual(|cx| cx.simulate_event(KeyUpEvent { keystroke }));
        }
    }

    fn enter(&mut self) {
        self.visual(|cx| cx.update(|window, _| window.activate_window()));
    }

    fn leave(&mut self) {
        if self.is_open() {
            self.visual(VisualTestContext::deactivate_window);
        }
    }

    fn wait(&mut self) {
        self.cx.executor().advance_clock(LOST_RELEASE_TIMEOUT);
        self.cx.run_until_parked();
    }

    fn record(&mut self, id: &str) {
        let id = SharedString::from(id.to_owned());
        self.settings.with_view(self.cx, |view, window, cx| {
            view.handle(Msg::Recording(Some(id)), window, cx)
        });
        self.cx.run_until_parked();
    }

    fn set_close_tab(&mut self, keys: &[&str]) {
        self.host.dispatch(crate::settings::panes::update_settings(
            SettingsPatch::new().set("shortcuts", serde_json::json!({ "closeTab": keys })),
        ));
        let state = self.host.store().snapshot();
        self.cx.update(|cx| keybindings::sync(&state, cx));
        self.cx.run_until_parked();
    }

    fn is_open(&mut self) -> bool {
        let settings = self.settings.into();
        self.cx.windows().contains(&settings)
    }

    fn tabs(&self) -> usize {
        self.host.store().snapshot().tabs.len()
    }

    fn query(&mut self) -> String {
        self.settings
            .read_view(self.cx, |view, _| view.query.clone())
    }
}

#[gpui::test]
fn ctrl_w_closes_settings_when_the_key_comes_up_and_no_tab(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    let tabs = desk.tabs();
    desk.down("ctrl-w");
    for _ in 0..40 {
        desk.held("ctrl-w");
        assert!(desk.is_open(), "a held key's repeats stay in Settings");
    }
    desk.up("ctrl-w");
    assert!(!desk.is_open());
    assert_eq!(desk.tabs(), tabs);
}

#[gpui::test]
fn ctrl_let_go_first_types_nothing_and_still_closes(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    send(desk.cx, desk.settings, "findInPage");
    desk.down("d o");
    desk.up("o");
    assert_eq!(desk.query(), "do", "the search field has the keyboard");
    desk.down("ctrl-w");
    for _ in 0..3 {
        desk.held("w");
    }
    assert_eq!(desk.query(), "do");
    assert!(desk.is_open());
    desk.up("w");
    assert!(!desk.is_open());
}

#[gpui::test]
fn another_key_let_go_leaves_settings_open_while_ctrl_w_is_down(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.down("a ctrl-w");
    desk.up("a");
    assert!(desk.is_open());
    desk.up("w");
    assert!(!desk.is_open());
}

#[gpui::test]
fn settings_left_with_the_key_down_stays_and_the_next_press_closes_it(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.leave();
    assert!(desk.is_open(), "leaving alone closes nothing");
    desk.enter();
    desk.down("ctrl-w");
    desk.leave();
    desk.enter();
    desk.up("w");
    assert!(desk.is_open());
    desk.down("ctrl-w");
    desk.up("w");
    assert!(!desk.is_open());
}

#[gpui::test]
fn a_release_that_never_arrives_closes_nothing_later(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.down("ctrl-w");
    for _ in 0..3 {
        desk.cx.executor().advance_clock(LOST_RELEASE_TIMEOUT / 2);
        desk.held("ctrl-w");
    }
    desk.up("w");
    assert!(!desk.is_open(), "each repeat shows the key is still down");

    let mut desk = Desk::new(desk.cx);
    desk.down("ctrl-w");
    desk.wait();
    desk.down("a");
    desk.up("a");
    assert!(desk.is_open());
    desk.down("ctrl-w");
    desk.up("w");
    assert!(!desk.is_open());
}

#[gpui::test]
fn ctrl_w_held_since_another_window_leaves_settings_open(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.held("ctrl-w");
    desk.held("ctrl-w");
    desk.up("w");
    assert!(desk.is_open());
    desk.down("ctrl-w");
    desk.up("w");
    assert!(!desk.is_open());
}

#[gpui::test]
fn a_letter_named_differently_without_ctrl_still_closes(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.down("ctrl-w");
    desk.up("ц");
    assert!(!desk.is_open());
}

#[gpui::test]
fn a_shortcut_recorded_as_ctrl_w_leaves_settings_open_while_held(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.record("closeTab");
    desk.down("ctrl-w");
    desk.held("ctrl-w");
    desk.held("ctrl-w");
    desk.up("w");
    assert!(desk.is_open());
    desk.settings.read_view(desk.cx, |view, _| {
        assert!(view.recording().is_none());
    });
    desk.down("ctrl-w");
    desk.up("w");
    assert!(!desk.is_open(), "the next press closes Settings");
}

#[gpui::test]
fn searching_shortcuts_by_ctrl_w_leaves_settings_open_while_held(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    send(desk.cx, desk.settings, "keyboardShortcuts");
    super::support::click_selector(desk.cx, desk.settings.into(), "shortcuts-key-search");
    desk.down("ctrl-w");
    desk.held("ctrl-w");
    desk.held("ctrl-w");
    desk.up("w");
    assert!(desk.is_open());
    let found = desk
        .settings
        .read_view(desk.cx, |view, _| view.shortcut_query.clone());
    assert_eq!(found, "Ctrl+W");
}

#[gpui::test]
fn a_changed_or_removed_close_tab_shortcut_counts_in_settings(cx: &mut TestAppContext) {
    let mut desk = Desk::new(cx);
    desk.set_close_tab(&[]);
    desk.down("ctrl-w");
    desk.up("w");
    assert!(desk.is_open(), "removed");
    desk.set_close_tab(&["y", "command", "shift"]);
    desk.down("ctrl-w");
    desk.up("w");
    assert!(desk.is_open(), "the old key");
    desk.down("ctrl-shift-y");
    desk.up("y");
    assert!(!desk.is_open(), "the new key");
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    CloseKey,
    CloseKeyRepeat,
    OtherKey,
    OtherKeyUp,
    KeyUp,
    Leave,
    Wait,
    Record,
}

const STEPS: [Step; 8] = [
    Step::CloseKey,
    Step::CloseKeyRepeat,
    Step::OtherKey,
    Step::OtherKeyUp,
    Step::KeyUp,
    Step::Leave,
    Step::Wait,
    Step::Record,
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Shown {
    #[default]
    Open,
    Closing,
    Closed,
}

#[derive(Clone, Copy, Debug, Default)]
struct Expected {
    settings: Shown,
    recording: bool,
    other_key_down: bool,
    recorded_key_down: bool,
}

impl Expected {
    fn follow(&mut self, step: Step) {
        let closing = self.settings == Shown::Closing;
        match step {
            Step::CloseKey if self.recording => {
                self.recording = false;
                self.recorded_key_down = true;
            }
            Step::CloseKeyRepeat if self.recording => self.recording = false,
            Step::CloseKey => self.settings = Shown::Closing,
            Step::CloseKeyRepeat => {}
            Step::OtherKey => self.other_key_down |= !closing,
            Step::OtherKeyUp if self.other_key_down => self.other_key_down = false,
            Step::KeyUp if self.recorded_key_down => self.recorded_key_down = false,
            Step::OtherKeyUp | Step::KeyUp if closing => self.settings = Shown::Closed,
            Step::OtherKeyUp | Step::KeyUp => {}
            Step::Wait if !closing => {}
            Step::Leave | Step::Wait => *self = Expected::default(),
            Step::Record => self.recording = true,
        }
    }
}

#[gpui::test]
fn every_order_of_keys_recording_and_leaving_closes_settings_at_the_right_step(
    cx: &mut TestAppContext,
) {
    const LENGTH: u32 = 3;
    let mut desk = Desk::new(cx);
    let tabs = desk.tabs();
    for case in 0..STEPS.len().pow(LENGTH) {
        desk.leave();
        if !desk.is_open() {
            let shared: Arc<dyn UiHost> = desk.host.clone();
            desk.settings = super::support::settings_window(desk.cx, shared);
        }
        desk.enter();
        let mut expected = Expected::default();
        let mut taken = Vec::new();
        for place in 0..LENGTH {
            let step = STEPS[case / STEPS.len().pow(place) % STEPS.len()];
            if expected.settings == Shown::Closed
                || (step == Step::Record && expected.settings == Shown::Closing)
            {
                break;
            }
            match step {
                Step::CloseKey => desk.down("ctrl-w"),
                Step::CloseKeyRepeat => desk.held("ctrl-w"),
                Step::OtherKey => desk.down("a"),
                Step::OtherKeyUp => desk.up("a"),
                Step::KeyUp => desk.up("w"),
                Step::Leave => {
                    desk.leave();
                    desk.enter();
                }
                Step::Wait => desk.wait(),
                Step::Record => desk.record("closeTab"),
            }
            expected.follow(step);
            taken.push(step);
            assert_eq!(
                desk.is_open(),
                expected.settings != Shown::Closed,
                "{taken:?} {expected:?}"
            );
        }
        assert_eq!(desk.tabs(), tabs, "{taken:?}");
    }
}
