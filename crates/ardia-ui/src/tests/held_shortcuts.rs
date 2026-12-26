use ardia_state::platform::Platform;
use gpui::{
    AnyWindowHandle, KeyDownEvent, Keystroke, Modifiers, ModifiersChangedEvent, PlatformInput,
    TestAppContext,
};

use super::shortcut_rebinds::rebound;
use super::support::Browser;
use crate::mock::HostCall;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Sent {
    New,
    Repeat,
    RepeatOnX11,
}

const REPEATS: [Sent; 2] = [Sent::Repeat, Sent::RepeatOnX11];

fn key(window: AnyWindowHandle, cx: &mut TestAppContext, keys: &'static str, sent: Sent) -> bool {
    let event = KeyDownEvent {
        keystroke: Keystroke::parse(keys).expect("keys"),
        is_held: sent == Sent::Repeat,
        prefer_character_input: false,
    };
    gpui::dispatch_native_key(sent == Sent::RepeatOnX11, Vec::new(), || {
        press(window, cx, event)
    })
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
fn a_held_search_shortcut_runs_once_and_the_next_press_runs_again(cx: &mut TestAppContext) {
    for platform in [Platform::Linux, Platform::Windows] {
        let browser = Browser::open_on(cx, platform);
        rebound(&browser, cx, &[("searchWithLittleArdia", Some("⌥⌘K"))]);
        toggles(&browser);
        for _ in 0..3 {
            key(browser.handle.into(), cx, "ctrl-alt-k", Sent::New);
            assert_eq!(toggles(&browser), 1, "{platform:?}");
            for repeat in REPEATS.repeat(2) {
                let left = key(browser.handle.into(), cx, "ctrl-alt-k", repeat);
                assert!(!left, "{platform:?} {repeat:?}: it types nothing");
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
    for sent in [Sent::New, Sent::Repeat, Sent::RepeatOnX11] {
        key(browser.handle.into(), cx, "ctrl-alt-j", sent);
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
    for repeat in REPEATS {
        assert!(!key(bar, cx, "ctrl-alt-k", repeat), "{repeat:?}");
    }
    for modifiers in [Modifiers::control(), Modifiers::none()] {
        let let_go = PlatformInput::ModifiersChanged(ModifiersChangedEvent {
            modifiers,
            ..Default::default()
        });
        bar.update(cx, |_, window, cx| window.dispatch_event(let_go, cx))
            .expect("the bar is open");
    }
    for repeat in REPEATS {
        assert!(!key(bar, cx, "k", repeat), "{repeat:?}");
    }
    assert!(key(bar, cx, "k", Sent::New), "a new press types");
    for repeat in REPEATS {
        assert!(key(bar, cx, "k", repeat), "{repeat:?} types, too");
    }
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
