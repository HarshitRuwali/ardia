use gpui::NativeViewId;
use gpui_util::ResultExt as _;
use x11rb::{
    connection::{Connection as _, RequestConnection as _},
    protocol::{
        damage::{self, ConnectionExt as _},
        xproto::{self, ConnectionExt as _},
    },
};

use super::{
    AttachedView, CHROMIUM_PAGE_PIXEL, NativeViewPlacement, PageBackground, X11NativeViews,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct FrameWatch {
    damage: damage::Damage,
    created_at: u16,
    armed_at: u16,
    replaced_at: Option<u16>,
}

impl FrameWatch {
    fn hears(self, event: &damage::NotifyEvent) -> bool {
        let since_created = |sequence: u16| sequence.wrapping_sub(self.created_at);
        let whole_page =
            event.area.width >= event.geometry.width && event.area.height >= event.geometry.height;
        self.damage == event.damage
            && since_created(event.sequence) >= since_created(self.armed_at)
            && self.replaced_at.is_none_or(|replaced| {
                whole_page && since_created(event.sequence) <= since_created(replaced)
            })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum FirstFrame {
    #[default]
    Hidden,
    Awaited {
        watch: Option<FrameWatch>,
        earlier: Option<FrameWatch>,
        keeps_page_below: bool,
    },
    Drawn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Change {
    Shown { covers_a_page: bool },
    Placed,
    Reshaped,
    Uncovered,
    Drew,
    Gone,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Steps {
    drop: Option<FrameWatch>,
    repaint: bool,
    cover_page: bool,
    watch: bool,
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

    fn hears(self, event: &damage::NotifyEvent) -> bool {
        match self {
            Self::Awaited { watch, earlier, .. } => [watch, earlier]
                .into_iter()
                .flatten()
                .any(|watch| watch.hears(event)),
            Self::Hidden | Self::Drawn => false,
        }
    }

    fn after(self, change: Change) -> (Self, Steps) {
        let kept = self.keeps_page_below();
        let ended = Steps {
            drop: self.watch(),
            ..Steps::default()
        };
        match (self, change) {
            (_, Change::Shown { covers_a_page }) => (
                Self::Awaited {
                    watch: None,
                    earlier: None,
                    keeps_page_below: covers_a_page,
                },
                ended,
            ),
            (Self::Awaited { .. }, Change::Placed | Change::Reshaped) => (
                Self::Awaited {
                    watch: None,
                    earlier: self.watch(),
                    keeps_page_below: kept,
                },
                Steps {
                    drop: self.watch(),
                    cover_page: change == Change::Placed && !kept,
                    watch: true,
                    ..Steps::default()
                },
            ),
            (
                Self::Awaited {
                    watch,
                    earlier,
                    keeps_page_below: true,
                },
                Change::Uncovered,
            ) => (
                Self::Awaited {
                    watch,
                    earlier,
                    keeps_page_below: false,
                },
                Steps {
                    repaint: true,
                    ..Steps::default()
                },
            ),
            (_, Change::Drew) => (Self::Drawn, ended),
            (_, Change::Gone) => (Self::Hidden, ended),
            (_, Change::Placed | Change::Reshaped | Change::Uncovered) => (self, Steps::default()),
        }
    }
}

pub(super) fn covers_a_page_below(
    placement: NativeViewPlacement,
    mut below: impl Iterator<Item = NativeViewPlacement>,
) -> bool {
    below.any(|below| below.container == placement.container)
}

impl X11NativeViews {
    pub(super) fn reports_damage(&self) -> bool {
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
            .filter(|attached| attached.watches_frames)
            .map(|attached| attached.first_frame == FirstFrame::Drawn)
    }

    pub(super) fn set_page_background(&self, attached: &AttachedView) {
        if !attached.view_alive {
            return;
        }
        let attributes = xproto::ChangeWindowAttributesAux::new();
        let attributes = if attached.background == PageBackground::KeepsPicture
            || attached.first_frame.keeps_page_below()
        {
            attributes.background_pixmap(x11rb::NONE)
        } else if attached.watches_frames {
            attributes.background_pixel(attached.host_pixel | 0xFF00_0000)
        } else {
            attributes.background_pixel(CHROMIUM_PAGE_PIXEL)
        };
        self.xcb
            .change_window_attributes(attached.view, &attributes)
            .log_err();
    }

    fn cover_kept_picture(&self, attached: &AttachedView) {
        if attached.background != PageBackground::KeepsPicture {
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
        self.set_page_background(attached);
    }

    pub(super) fn first_frame_changes(&self, attached: &mut AttachedView, change: Change) {
        let change = match change {
            Change::Shown { covers_a_page } => Change::Shown {
                covers_a_page: covers_a_page && attached.watches_frames,
            },
            Change::Placed | Change::Reshaped if !attached.watches_frames => return,
            change => change,
        };
        let kept = attached.first_frame.keeps_page_below();
        let (next, steps) = attached.first_frame.after(change);
        attached.first_frame = next;
        if let Some(watch) = steps.drop {
            self.xcb.damage_destroy(watch.damage).log_err();
        }
        if next.keeps_page_below() != kept {
            self.set_page_background(attached);
        }
        if steps.repaint {
            self.xcb
                .clear_area(true, attached.view, 0, 0, 0, 0)
                .log_err();
        }
        if steps.cover_page {
            self.cover_kept_picture(attached);
        }
        if steps.watch
            && let FirstFrame::Awaited { watch, earlier, .. } = &mut attached.first_frame
        {
            if let Some(earlier) = earlier {
                earlier.replaced_at = Some(self.change_began_at.get());
            }
            *watch = self.arm_frame_watch(attached.view).log_err();
            self.ask_for_a_frame(attached);
        }
    }

    fn ask_for_a_frame(&self, attached: &AttachedView) {
        let Some(placement) = attached.placement else {
            return;
        };
        let [_, _, width, height] = placement.view_window();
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

    pub(super) fn change_begins(&self) {
        if let Some(mark) = self.xcb.no_operation().log_err() {
            self.change_began_at.set(mark.sequence_number() as u16);
        }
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
            replaced_at: None,
        })
    }

    pub(crate) fn view_damaged(&self, event: &damage::NotifyEvent) {
        let mut views = self.views.borrow_mut();
        let Some(attached) = views.iter_mut().find(|attached| {
            attached.view == event.drawable && attached.first_frame.hears(event)
        }) else {
            return;
        };
        self.first_frame_changes(attached, Change::Drew);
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
                replaced_at: None,
            };
            assert!(!watch.hears(&damaged(3, created_at)));
            assert!(!watch.hears(&damaged(3, created_at.wrapping_add(1))));
            for later in [0, 1, 1 << 14, 1 << 15, 50_000] {
                assert!(watch.hears(&damaged(3, armed_at.wrapping_add(later))));
            }
            assert!(!watch.hears(&damaged(4, armed_at.wrapping_add(1))));

            let replaced = FrameWatch {
                replaced_at: Some(armed_at.wrapping_add(5)),
                ..watch
            };
            assert!(!replaced.hears(&damaged(3, created_at)));
            for (later, before_the_change) in [(0, true), (5, true), (6, false), (1 << 15, false)] {
                let event = damaged(3, armed_at.wrapping_add(later));
                assert_eq!(replaced.hears(&event), before_the_change);
            }
            let mut hole = damaged(3, armed_at.wrapping_add(1));
            hole.geometry.width = 800;
            hole.area.width = 90;
            assert!(!replaced.hears(&hole), "the server filled a closed hole");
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

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    enum Page {
        Hidden,
        Blank,
        Drew,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum DrawsWhile {
        Idle,
        PlacedUnwatched,
        WatchUnarmed,
        ArmedUnasked,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum Event {
        Shown(bool, DrawsWhile),
        Moved(bool, DrawsWhile),
        Reshaped(DrawsWhile),
        PageDraws,
        NoticeArrives,
        Hidden,
    }

    #[derive(Clone, Debug)]
    struct World {
        frame: FirstFrame,
        page: Page,
        drew_since_shown: bool,
        watched: Option<(FrameWatch, bool)>,
        asked: bool,
        notices: Vec<(damage::Damage, u16)>,
        sequence: u16,
    }

    const CREATED: u16 = 1;
    const ARMED: u16 = 2;
    const LATER: u16 = 3;
    const AFTER_THE_CHANGE: u16 = 4;
    const MOST_NOTICES: usize = 4;

    impl World {
        fn new() -> Self {
            Self {
                frame: FirstFrame::Hidden,
                page: Page::Hidden,
                drew_since_shown: false,
                watched: None,
                asked: false,
                notices: Vec::new(),
                sequence: 0,
            }
        }

        fn key(&self) -> String {
            let age = |damage: damage::Damage| u32::from(self.sequence) - damage;
            format!(
                "{:?} {} {} {:?} {} {:?} {} {:?}",
                std::mem::discriminant(&self.frame),
                self.frame.keeps_page_below(),
                self.earlier().is_some(),
                self.page,
                self.drew_since_shown,
                self.watched.map(|(_, heard)| heard),
                self.asked,
                self.notices
                    .iter()
                    .map(|(damage, sequence)| (age(*damage).min(2), *sequence))
                    .collect::<Vec<_>>()
            )
        }

        fn earlier(&self) -> Option<FrameWatch> {
            match self.frame {
                FirstFrame::Awaited { earlier, .. } => earlier,
                _ => None,
            }
        }

        fn page_draws(&mut self) {
            self.page = Page::Drew;
            self.drew_since_shown = true;
            if let Some((watch, heard @ false)) = &mut self.watched {
                self.notices.push((watch.damage, LATER));
                *heard = true;
            }
        }

        fn change(&mut self, change: Change, draws: DrawsWhile) {
            let covered = self.frame.keeps_page_below();
            let (next, steps) = self.frame.after(change);
            self.frame = next;
            assert_eq!(
                steps.drop,
                self.watched
                    .filter(|_| steps.drop.is_some())
                    .map(|(watch, _)| watch),
                "drops a watch the server doesn't have"
            );
            if let (Some((watch, false)), true) = (self.watched, steps.watch) {
                self.notices.push((watch.damage, AFTER_THE_CHANGE));
            }
            if steps.drop.is_some() {
                self.watched = None;
            }
            if steps.repaint || steps.cover_page {
                assert!(
                    !(covered && next.keeps_page_below()),
                    "paints over the page kept below"
                );
                assert_ne!(change, Change::Reshaped, "a new shape wipes a drawn frame");
                self.page = Page::Blank;
            }
            if !steps.watch {
                return;
            }
            if draws == DrawsWhile::PlacedUnwatched {
                self.page_draws();
            }
            assert_eq!(self.watched, None, "leaves a watch behind on the server");
            self.sequence += 1;
            let watch = FrameWatch {
                damage: u32::from(self.sequence),
                created_at: CREATED,
                armed_at: ARMED,
                replaced_at: None,
            };
            self.notices.push((watch.damage, CREATED));
            if draws == DrawsWhile::WatchUnarmed {
                self.page_draws();
            }
            self.watched = Some((watch, false));
            if draws == DrawsWhile::ArmedUnasked {
                self.page_draws();
            }
            let FirstFrame::Awaited {
                watch: known,
                earlier,
                ..
            } = &mut self.frame
            else {
                panic!("watches a page that isn't awaited");
            };
            if let Some(earlier) = earlier {
                earlier.replaced_at = Some(LATER);
            }
            *known = Some(watch);
            self.asked = true;
        }

        fn after(&self, event: Event) -> Option<Self> {
            let mut world = self.clone();
            let shown = self.page != Page::Hidden;
            match event {
                Event::Shown(covers_a_page, draws) if !shown => {
                    world.page = Page::Blank;
                    world.drew_since_shown = false;
                    world.change(Change::Shown { covers_a_page }, DrawsWhile::Idle);
                    world.change(Change::Placed, draws);
                }
                Event::Moved(covers_a_page, draws) if shown => {
                    if world.frame.keeps_page_below() && !covers_a_page {
                        world.change(Change::Uncovered, DrawsWhile::Idle);
                    }
                    world.change(Change::Placed, draws);
                }
                Event::Reshaped(draws) => world.change(Change::Reshaped, draws),
                Event::PageDraws if shown => {
                    world.asked = false;
                    world.page_draws();
                }
                Event::NoticeArrives if !self.notices.is_empty() => {
                    let (damage, sequence) = world.notices.remove(0);
                    if world.frame.hears(&damaged(damage, sequence)) {
                        world.change(Change::Drew, DrawsWhile::Idle);
                    }
                }
                Event::Hidden if shown => {
                    world.change(Change::Gone, DrawsWhile::Idle);
                    world.page = Page::Hidden;
                    world.asked = false;
                }
                _ => return None,
            }
            (world.notices.len() <= MOST_NOTICES).then_some(world)
        }

        fn holds(&self) {
            assert_eq!(
                self.watched.map(|(watch, _)| watch),
                self.frame.watch(),
                "the server and the app disagree on the watch: {self:?}"
            );
            assert_eq!(
                self.frame == FirstFrame::Hidden,
                self.page == Page::Hidden,
                "a page on screen is not followed: {self:?}"
            );
            if self.frame == FirstFrame::Drawn {
                assert!(self.drew_since_shown, "shown before it drew: {self:?}");
            }
        }

        fn settles(&self) {
            let mut world = self.clone();
            if world.page == Page::Hidden {
                return;
            }
            if world.asked {
                world = world.after(Event::PageDraws).unwrap_or_else(|| {
                    let mut world = self.clone();
                    world.asked = false;
                    world.page_draws();
                    world
                });
            }
            while !world.notices.is_empty() {
                world = world.after(Event::NoticeArrives).expect("a notice waits");
            }
            assert_eq!(
                (world.frame, world.page),
                (FirstFrame::Drawn, Page::Drew),
                "the page's frame is never noticed: {self:?}"
            );
        }
    }

    #[test]
    fn a_frame_read_after_the_next_change_still_counts() {
        for covers_a_page in [false, true] {
            for change in [
                Event::Moved(covers_a_page, DrawsWhile::Idle),
                Event::Reshaped(DrawsWhile::Idle),
            ] {
                for draws in [false, true] {
                    let mut world = World::new()
                        .after(Event::Shown(covers_a_page, DrawsWhile::Idle))
                        .unwrap();
                    if draws {
                        world = world.after(Event::PageDraws).unwrap();
                    }
                    world = world.after(change).unwrap();
                    while !world.notices.is_empty() {
                        world = world.after(Event::NoticeArrives).unwrap();
                    }
                    assert_eq!(world.frame == FirstFrame::Drawn, draws, "{change:?}");
                }
            }
        }
    }

    #[test]
    fn every_order_of_events_ends_with_the_page_shown_once_it_drew() {
        let moments = [
            DrawsWhile::Idle,
            DrawsWhile::PlacedUnwatched,
            DrawsWhile::WatchUnarmed,
            DrawsWhile::ArmedUnasked,
        ];
        let mut events = vec![Event::PageDraws, Event::NoticeArrives, Event::Hidden];
        for draws in moments {
            events.push(Event::Reshaped(draws));
            for covers_a_page in [false, true] {
                events.push(Event::Shown(covers_a_page, draws));
                events.push(Event::Moved(covers_a_page, draws));
            }
        }
        let mut seen = std::collections::HashSet::new();
        let mut open = vec![World::new()];
        let mut ended_drawn = false;
        while let Some(world) = open.pop() {
            world.holds();
            if !seen.insert(world.key()) {
                continue;
            }
            world.settles();
            ended_drawn |= world.frame == FirstFrame::Drawn;
            open.extend(events.iter().filter_map(|event| world.after(*event)));
        }
        assert!(ended_drawn && seen.len() > 100, "{} states", seen.len());
    }
}
