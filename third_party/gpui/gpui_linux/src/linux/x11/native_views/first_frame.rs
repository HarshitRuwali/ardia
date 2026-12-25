use gpui::NativeViewId;
use gpui_util::ResultExt as _;
use x11rb::{
    connection::{Connection as _, RequestConnection as _},
    protocol::{
        damage::{self, ConnectionExt as _},
        xproto::{self, ConnectionExt as _},
    },
};

use super::{AttachedView, NativeViewPlacement, X11NativeViews};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FrameWatch {
    damage: damage::Damage,
    created_at: u16,
    armed_at: u16,
}

impl FrameWatch {
    fn hears(self, event: &damage::NotifyEvent) -> bool {
        let since_created = |sequence: u16| sequence.wrapping_sub(self.created_at);
        self.damage == event.damage && since_created(event.sequence) >= since_created(self.armed_at)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum FirstFrame {
    #[default]
    Hidden,
    Awaited {
        watch: Option<FrameWatch>,
        keeps_page_below: bool,
    },
    Drawn,
}

impl FirstFrame {
    pub(super) fn keeps_page_below(self) -> bool {
        matches!(
            self,
            Self::Awaited {
                keeps_page_below: true,
                ..
            }
        )
    }

    fn watch(self) -> Option<FrameWatch> {
        match self {
            Self::Awaited { watch, .. } => watch,
            Self::Hidden | Self::Drawn => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum UndrawnPage {
    PaintsItself,
    ShowsHost,
    KeepsPixels,
}

pub(super) fn covers_a_page_below(
    placement: NativeViewPlacement,
    mut below: impl Iterator<Item = NativeViewPlacement>,
) -> bool {
    below.any(|below| below.container == placement.container)
}

impl X11NativeViews {
    fn reports_damage(&self) -> bool {
        if let Some(known) = self.damage.get() {
            return known;
        }
        let reports = self
            .xcb
            .extension_information(damage::X11_EXTENSION_NAME)
            .ok()
            .flatten()
            .is_some()
            && self
                .xcb
                .damage_query_version(1, 1)
                .ok()
                .and_then(|cookie| cookie.reply().ok())
                .is_some();
        self.damage.set(Some(reports));
        reports
    }

    pub(crate) fn frame_shown(&self, id: NativeViewId) -> Option<bool> {
        self.views
            .borrow()
            .iter()
            .find(|attached| attached.id == id && attached.view_alive)
            .filter(|attached| attached.undrawn != UndrawnPage::PaintsItself)
            .map(|attached| attached.first_frame == FirstFrame::Drawn)
    }

    pub(super) fn stop_painting_undrawn(
        &self,
        view: xproto::Window,
        host_depth: Option<u8>,
    ) -> UndrawnPage {
        if !self.shapes || !self.reports_damage() {
            return UndrawnPage::PaintsItself;
        }
        let depth = self
            .xcb
            .get_geometry(view)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .map(|geometry| geometry.depth);
        let (Some(depth), Some(host_depth)) = (depth, host_depth) else {
            return UndrawnPage::PaintsItself;
        };
        let (background, undrawn) = if depth == host_depth {
            (
                u32::from(xproto::BackPixmap::PARENT_RELATIVE),
                UndrawnPage::ShowsHost,
            )
        } else {
            (x11rb::NONE, UndrawnPage::KeepsPixels)
        };
        self.xcb
            .change_window_attributes(
                view,
                &xproto::ChangeWindowAttributesAux::new().background_pixmap(background),
            )
            .map_err(anyhow::Error::from)
            .and_then(|cookie| cookie.check().map_err(anyhow::Error::from))
            .log_err()
            .map_or(UndrawnPage::PaintsItself, |()| undrawn)
    }

    fn cover_kept_pixels(&self, attached: &AttachedView) {
        if attached.undrawn != UndrawnPage::KeepsPixels {
            return;
        }
        self.xcb
            .change_window_attributes(
                attached.view,
                &xproto::ChangeWindowAttributesAux::new()
                    .background_pixel(attached.host_pixel | 0xFF00_0000),
            )
            .log_err();
        self.xcb
            .clear_area(true, attached.view, 0, 0, 0, 0)
            .log_err();
        self.xcb
            .change_window_attributes(
                attached.view,
                &xproto::ChangeWindowAttributesAux::new().background_pixmap(x11rb::NONE),
            )
            .log_err();
    }

    pub(super) fn before_first_frame(&self, attached: &mut AttachedView, covers_a_page: bool) {
        self.forget_frame_watch(attached);
        let keeps_page_below = covers_a_page && attached.undrawn != UndrawnPage::PaintsItself;
        if keeps_page_below {
            self.xcb
                .change_window_attributes(
                    attached.container,
                    &xproto::ChangeWindowAttributesAux::new().background_pixmap(x11rb::NONE),
                )
                .log_err();
        }
        attached.first_frame = FirstFrame::Awaited {
            watch: None,
            keeps_page_below,
        };
    }

    pub(super) fn watch_placed_page(&self, attached: &mut AttachedView) {
        let covers_nothing = matches!(
            attached.first_frame,
            FirstFrame::Awaited {
                keeps_page_below: false,
                ..
            }
        );
        if covers_nothing {
            self.cover_kept_pixels(attached);
        }
        self.watch_first_frame(attached);
    }

    pub(super) fn watch_first_frame(&self, attached: &mut AttachedView) {
        let FirstFrame::Awaited {
            watch: old,
            keeps_page_below,
        } = attached.first_frame
        else {
            return;
        };
        if attached.undrawn == UndrawnPage::PaintsItself {
            return;
        }
        if let Some(old) = old {
            self.xcb.damage_destroy(old.damage).log_err();
        }
        attached.first_frame = FirstFrame::Awaited {
            watch: self.arm_frame_watch(attached.view).log_err(),
            keeps_page_below,
        };
        if old.is_some() {
            self.ask_for_a_frame(attached);
        }
    }

    fn ask_for_a_frame(&self, attached: &AttachedView) {
        let Some(NativeViewPlacement {
            view: [_, _, width, height],
            ..
        }) = attached.placement
        else {
            return;
        };
        let expose = xproto::ExposeEvent {
            response_type: xproto::EXPOSE_EVENT,
            sequence: 0,
            window: attached.view,
            x: 0,
            y: 0,
            width: width as u16,
            height: height as u16,
            count: 0,
        };
        self.xcb
            .send_event(false, attached.view, xproto::EventMask::EXPOSURE, expose)
            .log_err();
    }

    fn arm_frame_watch(&self, view: xproto::Window) -> anyhow::Result<FrameWatch> {
        let damage = self.xcb.generate_id()?;
        let created = self
            .xcb
            .damage_create(damage, view, damage::ReportLevel::NON_EMPTY)?;
        let armed = self.xcb.damage_subtract(damage, x11rb::NONE, x11rb::NONE)?;
        Ok(FrameWatch {
            damage,
            created_at: created.sequence_number() as u16,
            armed_at: armed.sequence_number() as u16,
        })
    }

    pub(super) fn stop_keeping_page_below(&self, attached: &mut AttachedView) {
        let FirstFrame::Awaited {
            watch,
            keeps_page_below: true,
        } = attached.first_frame
        else {
            return;
        };
        attached.first_frame = FirstFrame::Awaited {
            watch,
            keeps_page_below: false,
        };
        self.restore_host_background(attached);
        for window in [attached.container, attached.view] {
            self.xcb.clear_area(true, window, 0, 0, 0, 0).log_err();
        }
    }

    pub(super) fn forget_frame_watch(&self, attached: &mut AttachedView) {
        let before = std::mem::take(&mut attached.first_frame);
        if let Some(watch) = before.watch() {
            self.xcb.damage_destroy(watch.damage).log_err();
        }
        if before.keeps_page_below() {
            self.restore_host_background(attached);
        }
    }

    fn restore_host_background(&self, attached: &AttachedView) {
        self.xcb
            .change_window_attributes(
                attached.container,
                &xproto::ChangeWindowAttributesAux::new().background_pixel(attached.host_pixel),
            )
            .log_err();
    }

    pub(crate) fn view_damaged(&self, event: &damage::NotifyEvent) {
        let mut views = self.views.borrow_mut();
        let Some(attached) = views.iter_mut().find(|attached| {
            attached.view == event.drawable
                && attached
                    .first_frame
                    .watch()
                    .is_some_and(|watch| watch.hears(event))
        }) else {
            return;
        };
        self.forget_frame_watch(attached);
        attached.first_frame = FirstFrame::Drawn;
        self.xcb.flush().log_err();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Point, ScaledPixels, size};

    fn placed(container: [i32; 4]) -> NativeViewPlacement {
        NativeViewPlacement {
            container,
            view: [0, 0, container[2], container[3]],
            round_visible: false,
            layout: size(
                ScaledPixels(container[2] as f32),
                ScaledPixels(container[3] as f32),
            ),
            scales: Point { x: 1., y: 1. },
        }
    }

    fn damaged(damage: damage::Damage, sequence: u16) -> damage::NotifyEvent {
        damage::NotifyEvent {
            response_type: 0,
            level: damage::ReportLevel::NON_EMPTY,
            sequence,
            drawable: 7,
            damage,
            timestamp: 0,
            area: xproto::Rectangle::default(),
            geometry: xproto::Rectangle::default(),
        }
    }

    #[test]
    fn only_damage_after_the_watch_was_armed_is_a_frame() {
        for created_at in [40, 0, u16::MAX - 1, u16::MAX] {
            let armed_at = created_at.wrapping_add(2);
            let watch = FrameWatch {
                damage: 3,
                created_at,
                armed_at,
            };
            assert!(!watch.hears(&damaged(3, created_at)));
            assert!(!watch.hears(&damaged(3, created_at.wrapping_add(1))));
            for later in [0, 1, 1 << 14, 1 << 15, 50_000] {
                assert!(watch.hears(&damaged(3, armed_at.wrapping_add(later))));
            }
            assert!(!watch.hears(&damaged(4, armed_at.wrapping_add(1))));
        }
    }

    #[test]
    fn only_a_page_in_the_same_place_is_kept_below() {
        let page = placed([200, 50, 1000, 700]);
        let peek = placed([300, 80, 800, 600]);
        let beside = placed([1200, 50, 1000, 700]);
        assert!(covers_a_page_below(page, [page].into_iter()));
        assert!(covers_a_page_below(page, [beside, page].into_iter()));
        assert!(!covers_a_page_below(peek, [page].into_iter()));
        assert!(!covers_a_page_below(beside, [page].into_iter()));
        assert!(!covers_a_page_below(page, std::iter::empty()));
    }
}
