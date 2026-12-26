use ardia_state::platform::Platform;
use gpui::{AnyWindowHandle, KeyDownEvent, Keystroke, PlatformInput, TestAppContext};

use super::shortcut_rebinds::rebound;
use super::support::Browser;

#[derive(Clone, Copy, Debug)]
enum Press {
    New,
    Repeat,
    X11Repeat,
}

fn send(browser: &Browser, cx: &mut TestAppContext, event: KeyDownEvent, press: Press) -> bool {
    let window: AnyWindowHandle = browser.handle.into();
    let event = PlatformInput::KeyDown(KeyDownEvent {
        is_held: matches!(press, Press::Repeat),
        ..event
    });
    let left = window
        .update(cx, |_, window, cx| {
            gpui::dispatch_native_key(matches!(press, Press::X11Repeat), Vec::new(), || {
                window.dispatch_event(event, cx).propagate
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    left
}

fn key(browser: &Browser, cx: &mut TestAppContext, keys: &'static str, press: Press) -> bool {
    let event = KeyDownEvent {
        keystroke: Keystroke::parse(keys).expect("keys"),
        is_held: false,
        prefer_character_input: false,
    };
    send(browser, cx, event, press)
}

fn hides_the_sidebar(browser: &Browser) -> bool {
    browser.state().auto_hides_tabs(browser.window.as_str())
}

#[gpui::test]
fn a_held_sidebar_shortcut_toggles_the_sidebar_once_per_press(cx: &mut TestAppContext) {
    for (platform, glyphs, keys) in [
        (Platform::Linux, None, "ctrl-s"),
        (Platform::Linux, None, "ctrl-shift-l"),
        (Platform::Linux, Some("⌥⌘B"), "ctrl-alt-b"),
        (Platform::Linux, Some("F8"), "f8"),
        (Platform::Windows, None, "ctrl-s"),
        (Platform::Windows, Some("⌥⌘B"), "ctrl-alt-b"),
        (Platform::Mac, None, "cmd-s"),
    ] {
        let browser = Browser::open_on(cx, platform);
        if glyphs.is_some() {
            rebound(&browser, cx, &[("toggleSidebar", glyphs)]);
        }
        let mut expected = hides_the_sidebar(&browser);
        for repeat in [Press::Repeat, Press::X11Repeat, Press::Repeat] {
            expected = !expected;
            for press in [Press::New, repeat, repeat, repeat] {
                let left = key(&browser, cx, keys, press);
                assert!(!left, "{platform:?} {keys}: nothing else hears it");
                assert_eq!(
                    hides_the_sidebar(&browser),
                    expected,
                    "{platform:?} {keys}, {press:?}"
                );
            }
        }
    }
}

#[gpui::test]
fn other_held_shortcuts_still_repeat(cx: &mut TestAppContext) {
    let browser = Browser::open_on(cx, Platform::Linux);
    let tabs = browser.state().tabs.len();
    rebound(&browser, cx, &[("duplicateTab", Some("⌥⌘J"))]);
    for press in [Press::New, Press::Repeat, Press::X11Repeat] {
        key(&browser, cx, "ctrl-alt-j", press);
    }
    assert_eq!(browser.state().tabs.len(), tabs + 3);
}

#[gpui::test]
fn a_held_character_that_shares_the_shortcuts_keys_keeps_typing(cx: &mut TestAppContext) {
    let browser = Browser::open_on(cx, Platform::Windows);
    rebound(&browser, cx, &[("toggleSidebar", Some("⌥⌘Q"))]);
    browser.run(cx, "focusCommandBar");
    browser.redraw(cx);
    let before = hides_the_sidebar(&browser);
    for press in [Press::New, Press::Repeat, Press::X11Repeat] {
        let typed = KeyDownEvent {
            keystroke: Keystroke::parse("ctrl-alt-q->@").expect("keys"),
            is_held: false,
            prefer_character_input: true,
        };
        assert!(send(&browser, cx, typed, press), "{press:?}");
    }
    assert_eq!(hides_the_sidebar(&browser), before);
}
