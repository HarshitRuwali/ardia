use ardia_state::platform::Platform;
use gpui::{
    AnyWindowHandle, KeyDownEvent, Keystroke, Modifiers, ModifiersChangedEvent, PlatformInput,
    TestAppContext,
};

use super::shortcut_rebinds::rebound;
use super::support::Browser;
use crate::mock::HostCall;

fn key(
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
    keys: &'static str,
    is_held: bool,
) -> bool {
    let event = KeyDownEvent {
        keystroke: Keystroke::parse(keys).expect("keys"),
        is_held,
        prefer_character_input: false,
    };
    press(window, cx, event)
}

fn press(window: AnyWindowHandle, cx: &mut TestAppContext, event: KeyDownEvent) -> bool {
    let left = window
        .update(cx, |_, window, cx| {
            window
                .dispatch_event(PlatformInput::KeyDown(event), cx)
                .propagate
        })
        .expect("the window is open");
    cx.run_until_parked();
    left
}

fn toggles(browser: &Browser) -> usize {
    let calls = browser.host.take_calls();
    let toggle = |call: &&HostCall| matches!(call, HostCall::AppCommand { command, .. } if command == "searchWithLittleArdia");
    calls.iter().filter(toggle).count()
}

#[gpui::test]
fn a_held_sidebar_shortcut_toggles_the_sidebar_once_per_press(cx: &mut TestAppContext) {
    for platform in [Platform::Linux, Platform::Windows] {
        for (glyphs, keys) in [
            (None, "ctrl-s"),
            (None, "ctrl-shift-l"),
            (Some("⌥⌘B"), "ctrl-alt-b"),
            (Some("F8"), "f8"),
        ] {
            let browser = Browser::open_on(cx, platform);
            if glyphs.is_some() {
                rebound(&browser, cx, &[("toggleSidebar", glyphs)]);
            }
            let hidden = || {
                let state = browser.state();
                state.auto_hides_tabs(browser.window.as_str())
            };
            let mut expected = hidden();
            for _ in 0..3 {
                expected = !expected;
                for is_held in [false, true, true, true] {
                    let left = key(browser.handle.into(), cx, keys, is_held);
                    assert!(!left, "{platform:?} {keys}: nothing else hears it");
                    assert_eq!(hidden(), expected, "{platform:?} {keys}, held {is_held}");
                }
            }
        }
    }
}

#[gpui::test]
fn a_held_search_shortcut_runs_once_and_the_next_press_runs_again(cx: &mut TestAppContext) {
    for platform in [Platform::Linux, Platform::Windows] {
        let browser = Browser::open_on(cx, platform);
        rebound(&browser, cx, &[("searchWithLittleArdia", Some("⌥⌘K"))]);
        toggles(&browser);
        for _ in 0..3 {
            key(browser.handle.into(), cx, "ctrl-alt-k", false);
            assert_eq!(toggles(&browser), 1, "{platform:?}");
            for _ in 0..4 {
                let left = key(browser.handle.into(), cx, "ctrl-alt-k", true);
                assert!(!left, "{platform:?}: a repeat types nothing");
            }
            assert_eq!(toggles(&browser), 0, "{platform:?}");
        }
    }
}

#[gpui::test]
fn other_held_shortcuts_still_repeat(cx: &mut TestAppContext) {
    let browser = Browser::open_on(cx, Platform::Linux);
    let tabs = browser.state().tabs.len();
    rebound(&browser, cx, &[("duplicateTab", Some("⌥⌘J"))]);
    for is_held in [false, true, true] {
        key(browser.handle.into(), cx, "ctrl-alt-j", is_held);
    }
    assert_eq!(browser.state().tabs.len(), tabs + 3);
}

#[gpui::test]
fn the_search_bar_ignores_a_key_held_since_before_it_opened(cx: &mut TestAppContext) {
    let browser = Browser::open_on(cx, Platform::Linux);
    let bar = cx
        .update(|cx| crate::little_search::open(browser.host.clone(), true, cx))
        .expect("the search bar opens");
    cx.run_until_parked();
    assert!(!key(bar, cx, "ctrl-alt-k", true));
    for modifiers in [Modifiers::control(), Modifiers::none()] {
        let let_go = PlatformInput::ModifiersChanged(ModifiersChangedEvent {
            modifiers,
            ..Default::default()
        });
        bar.update(cx, |_, window, cx| window.dispatch_event(let_go, cx))
            .expect("the bar is open");
    }
    assert!(!key(bar, cx, "k", true));
    assert!(key(bar, cx, "k", false), "a new press types");
    assert!(key(bar, cx, "k", true), "and so do its repeats");
}

#[gpui::test]
fn a_held_character_that_shares_the_shortcuts_keys_keeps_typing(cx: &mut TestAppContext) {
    let browser = Browser::open_on(cx, Platform::Windows);
    rebound(&browser, cx, &[("searchWithLittleArdia", Some("⌥⌘Q"))]);
    browser.run(cx, "focusCommandBar");
    browser.redraw(cx);
    toggles(&browser);
    for is_held in [false, true, true] {
        let typed = KeyDownEvent {
            keystroke: Keystroke::parse("ctrl-alt-q->@").expect("keys"),
            is_held,
            prefer_character_input: true,
        };
        assert!(press(browser.handle.into(), cx, typed), "held {is_held}");
    }
    assert_eq!(toggles(&browser), 0);
}
