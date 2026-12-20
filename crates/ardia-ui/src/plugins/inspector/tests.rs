use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, AppContext, Bounds, Entity, IntoElement, Modifiers, Pixels, TestAppContext,
    VisualTestContext, div,
};

use super::model::{
    AppReport, InspectorAction, InspectorSource, PluginReport, ProcessRow, Stream, TailLine,
    ViewTimingRow, install_source,
};
use super::view::PluginInspectorView;
use crate::chrome_slots::{self, Composition, Contribution, SlotContext, SlotHandle, SlotId};

#[derive(Default)]
struct Fake {
    actions: RefCell<Vec<InspectorAction>>,
    paused: RefCell<bool>,
}

impl InspectorSource for Fake {
    fn report(&self, _cx: &App) -> AppReport {
        AppReport {
            safe_mode: self
                .paused
                .borrow()
                .then(|| "Every plugin is paused.".to_owned()),
            plugins: vec![PluginReport {
                id: "a".into(),
                owner: "plugin:a".into(),
                name: "Alpha".into(),
                version: "1.0.0".into(),
                running: true,
                runtime: 7,
                processes: vec![ProcessRow {
                    id: 4,
                    pid: 4242,
                    argv: vec!["opencode".into(), "run".into()],
                    cpu_percent: Some(12.5),
                    rss_bytes: Some(32 * 1024 * 1024),
                    tail: vec![
                        TailLine {
                            stream: Stream::Stdout,
                            text: "ready".into(),
                        },
                        TailLine {
                            stream: Stream::Stderr,
                            text: "warned".into(),
                        },
                    ],
                }],
                console: vec![ardia_shell::ConsoleLine {
                    at_ms: 1,
                    level: ardia_shell::ConsoleLevel::Warn,
                    message: "careful".into(),
                }],
                views: vec![ViewTimingRow {
                    view: "src/panel.tsx".into(),
                    renders: 3,
                    last_ms: 0.4,
                    average_ms: 0.5,
                    peak_ms: 0.9,
                }],
                last_reload_ms: Some(12.0),
                ..PluginReport::default()
            }],
        }
    }

    fn request_safe_mode(&self, on: bool, cx: &mut App) {
        let action = if on {
            InspectorAction::EnterSafeMode
        } else {
            InspectorAction::ExitSafeMode
        };
        self.act(action, cx);
    }

    fn act(&self, action: InspectorAction, _cx: &mut App) {
        if action == InspectorAction::ExitSafeMode {
            *self.paused.borrow_mut() = false;
        }
        self.actions.borrow_mut().push(action);
    }
}

fn badge(_: &SlotContext<'_>, inner: Option<AnyElement>) -> AnyElement {
    inner.unwrap_or_else(|| div().into_any_element())
}

fn open(
    cx: &mut TestAppContext,
) -> (
    Rc<Fake>,
    Entity<PluginInspectorView>,
    VisualTestContext,
    SlotHandle,
) {
    let fake = Rc::new(Fake::default());
    let handle = cx.update(|cx| {
        install_source(fake.clone(), cx);
        chrome_slots::register(
            Contribution::new(
                "plugin:a",
                SlotId::ContentOverlay,
                Composition::Append,
                badge,
            ),
            cx,
        )
    });
    let (view, visual) = cx.add_window_view(|_, cx| PluginInspectorView::new(cx));
    let visual = visual.clone();
    visual.run_until_parked();
    (fake, view, visual, handle)
}

fn bounds(visual: &mut VisualTestContext, selector: &str) -> Bounds<Pixels> {
    let selector: &'static str = Box::leak(selector.to_owned().into_boxed_str());
    visual.debug_bounds(selector).expect(selector)
}

fn click(visual: &mut VisualTestContext, selector: &str) {
    let at = bounds(visual, selector).center();
    visual.simulate_click(at, Modifiers::none());
    visual.run_until_parked();
}

#[gpui::test]
fn the_inspector_lists_processes_slots_console_and_timings_per_plugin(cx: &mut TestAppContext) {
    let (_fake, view, mut visual, handle) = open(cx);
    let id = handle.id();
    view.read_with(&visual, |view, _| {
        let section = view.snapshot().plugin("a").expect("the plugin is listed");
        assert_eq!(section.report.processes[0].pid, 4242);
        assert_eq!(section.slots.len(), 1);
        assert_eq!(section.slots[0].contribution, id);
        assert_eq!(section.slots[0].place.as_ref(), "content.overlay");
    });
    bounds(&mut visual, "inspector-kill:a:7:4");
    bounds(&mut visual, &format!("inspector-slot:{id}"));
    bounds(&mut visual, "inspector-reload:a");
    cx.update(|cx| assert!(handle.dispose(cx)));
}

#[gpui::test]
fn muting_one_slot_hides_only_that_contribution_and_unmuting_brings_it_back(
    cx: &mut TestAppContext,
) {
    let (_fake, view, mut visual, handle) = open(cx);
    let id = handle.id();
    assert!(cx.read(|_| chrome_slots::contributed(SlotId::ContentOverlay)));
    click(&mut visual, &format!("inspector-mute:{id}"));
    assert!(cx.read(|cx| chrome_slots::contribution_muted(id, cx)));
    assert!(!cx.read(|_| chrome_slots::contributed(SlotId::ContentOverlay)));
    view.read_with(&visual, |view, _| {
        assert!(view.snapshot().plugin("a").unwrap().slots[0].muted);
    });
    click(&mut visual, &format!("inspector-mute:{id}"));
    assert!(!cx.read(|cx| chrome_slots::contribution_muted(id, cx)));
    assert!(cx.read(|_| chrome_slots::contributed(SlotId::ContentOverlay)));
    cx.update(|cx| assert!(handle.dispose(cx)));
    assert!(!cx.read(|cx| chrome_slots::contribution_muted(id, cx)));
}

#[gpui::test]
fn hovering_a_slot_row_highlights_its_live_chrome_and_leaving_clears_it(cx: &mut TestAppContext) {
    let (_fake, _view, mut visual, handle) = open(cx);
    let id = handle.id();
    let row = bounds(&mut visual, &format!("inspector-slot:{id}"));
    visual.simulate_mouse_move(row.center(), None, Modifiers::none());
    visual.run_until_parked();
    assert_eq!(cx.read(|_| chrome_slots::highlighted()), Some(id));
    let away = gpui::point(row.center().x, row.bottom() + gpui::px(200.0));
    visual.simulate_mouse_move(away, None, Modifiers::none());
    visual.run_until_parked();
    assert_eq!(cx.read(|_| chrome_slots::highlighted()), None);
    cx.update(|cx| assert!(handle.dispose(cx)));
}

#[gpui::test]
fn reload_kill_and_disable_reach_the_plugin_manager(cx: &mut TestAppContext) {
    let (fake, _view, mut visual, handle) = open(cx);
    click(&mut visual, "inspector-reload:a");
    click(&mut visual, "inspector-kill:a:7:4");
    click(&mut visual, "inspector-disable:a");
    assert_eq!(
        *fake.actions.borrow(),
        vec![
            InspectorAction::Reload("a".into()),
            InspectorAction::Kill {
                plugin: "a".into(),
                runtime: 7,
                process: 4,
            },
            InspectorAction::Disable("a".into()),
        ]
    );
    cx.update(|cx| assert!(handle.dispose(cx)));
}

#[gpui::test]
fn safe_mode_from_the_inspector_latches_chrome_and_the_banner_offers_a_way_out(
    cx: &mut TestAppContext,
) {
    let (fake, view, mut visual, handle) = open(cx);
    click(&mut visual, "inspector-enter-safe-mode");
    assert!(cx.read(chrome_slots::is_latched));
    assert!(!cx.read(|_| chrome_slots::contributed(SlotId::ContentOverlay)));
    *fake.paused.borrow_mut() = true;
    view.update(&mut visual, |view, cx| view.refresh(cx));
    visual.run_until_parked();
    bounds(&mut visual, "inspector-safe-mode-banner");
    click(&mut visual, "inspector-exit-safe-mode");
    assert!(!cx.read(chrome_slots::is_latched));
    assert!(cx.read(|_| chrome_slots::contributed(SlotId::ContentOverlay)));
    assert_eq!(
        *fake.actions.borrow(),
        Vec::<InspectorAction>::new(),
        "the chrome latch hands Safe Mode to the manager through its own observer"
    );
    cx.update(|cx| assert!(handle.dispose(cx)));
}

#[gpui::test]
fn the_inspector_window_closes_without_leaving_a_highlight_behind(cx: &mut TestAppContext) {
    let handle = cx.update(|cx| {
        install_source(Rc::new(Fake::default()), cx);
        chrome_slots::register(
            Contribution::new(
                "plugin:a",
                SlotId::ContentOverlay,
                Composition::Append,
                badge,
            ),
            cx,
        )
    });
    let id = handle.id();
    let view = cx.update(|cx| cx.new(PluginInspectorView::new));
    view.update(cx, |view, cx| view.hover(Some(id), cx));
    assert_eq!(cx.read(|_| chrome_slots::highlighted()), Some(id));
    drop(view);
    cx.update(|_| {});
    cx.run_until_parked();
    assert_eq!(cx.read(|_| chrome_slots::highlighted()), None);
    cx.update(|cx| assert!(handle.dispose(cx)));
}

const INTERFACE_SCALES: [f32; 3] = [0.8, 1.0, 1.5];

fn title_layout(
    cx: &mut TestAppContext,
    platform: ardia_state::shortcuts::Platform,
    scale: f32,
) -> (Bounds<Pixels>, Bounds<Pixels>, Bounds<Pixels>) {
    crate::window::caption_buttons::draw_as(Some(platform));
    crate::scale::set(scale);
    let (_fake, _view, mut visual, handle) = open(cx);
    let title = bounds(&mut visual, "inspector-title");
    let titlebar = bounds(&mut visual, "inspector-titlebar");
    let body = bounds(&mut visual, "inspector-body");
    cx.update(|cx| assert!(handle.dispose(cx)));
    crate::scale::set(1.0);
    crate::window::caption_buttons::draw_as(None);
    (title, titlebar, body)
}

#[gpui::test]
fn on_mac_the_title_clears_the_traffic_lights_and_shares_their_row(cx: &mut TestAppContext) {
    use crate::primitives::theme_bridge::{TRAFFIC_LIGHT_BUTTON, traffic_light_origin};
    use crate::window::caption_buttons::LIGHT_PITCH;
    use ardia_theme::layout::lights::SETTINGS_CENTER;

    for scale in INTERFACE_SCALES {
        let (title, titlebar, body) =
            title_layout(cx, ardia_state::shortcuts::Platform::Mac, scale);
        crate::scale::set(scale);
        let lights = traffic_light_origin(SETTINGS_CENTER);
        crate::scale::set(1.0);
        let lights_right = lights.x + gpui::px(2.0 * LIGHT_PITCH + TRAFFIC_LIGHT_BUTTON);
        let lights_middle = lights.y + gpui::px(TRAFFIC_LIGHT_BUTTON / 2.0);
        assert!(
            title.left() > lights_right,
            "at {scale}x the title starts at {:?}, lights end at {lights_right:?}",
            title.left()
        );
        assert!(
            (titlebar.center().y - lights_middle).abs() <= gpui::px(1.0),
            "at {scale}x the titlebar row is centered at {:?}, lights at {lights_middle:?}",
            titlebar.center().y
        );
        assert!(body.top() >= titlebar.bottom(), "{scale}x");
    }
}

#[gpui::test]
fn without_traffic_lights_the_title_keeps_the_content_margin(cx: &mut TestAppContext) {
    use crate::primitives::tokens::space;

    for platform in [
        ardia_state::shortcuts::Platform::Linux,
        ardia_state::shortcuts::Platform::Windows,
    ] {
        for scale in INTERFACE_SCALES {
            let (title, titlebar, body) = title_layout(cx, platform, scale);
            assert_eq!(title.left(), gpui::px(space::XL), "{platform:?} {scale}x");
            assert!(body.top() >= titlebar.bottom(), "{platform:?} {scale}x");
        }
    }
}

#[gpui::test]
fn the_traffic_lights_follow_an_interface_scale_change_in_the_open_window(
    cx: &mut TestAppContext,
) {
    use crate::primitives::theme_bridge::traffic_light_origin;
    use ardia_theme::layout::lights::SETTINGS_CENTER;

    crate::scale::set(1.0);
    let (_fake, view, mut visual, handle) = open(cx);
    let at_one = traffic_light_origin(SETTINGS_CENTER);
    assert_eq!(visual.read(|cx| view.read(cx).lights()), Some(at_one));

    crate::scale::set(1.5);
    let at_one_and_a_half = traffic_light_origin(SETTINGS_CENTER);
    visual.update(|window, _| window.refresh());
    visual.run_until_parked();
    let placed = visual.read(|cx| view.read(cx).lights());
    let titlebar = bounds(&mut visual, "inspector-titlebar");
    crate::scale::set(1.0);
    cx.update(|cx| assert!(handle.dispose(cx)));

    assert_ne!(at_one, at_one_and_a_half);
    assert_eq!(placed, Some(at_one_and_a_half));
    let lights_middle = at_one_and_a_half.y
        + gpui::px(crate::primitives::theme_bridge::TRAFFIC_LIGHT_BUTTON / 2.0);
    assert!((titlebar.center().y - lights_middle).abs() <= gpui::px(1.0));
}
