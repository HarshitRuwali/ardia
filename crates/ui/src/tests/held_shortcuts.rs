use gpui::{AnyWindowHandle, KeyDownEvent, Keystroke, PlatformInput, TestAppContext};
use state::platform::Platform;

use super::shortcut_rebinds::rebound;
use super::shortcuts_in_every_window::{LISTENING, finish_setup, open};
use super::support::Browser;
use crate::host::UtilityWindowKind;

#[derive(Clone, Copy, Debug)]
enum Press {
    New,
    Repeat,
    X11Repeat,
    WorkedOut,
    SeemsTo,
}

impl Press {
    fn native(self) -> gpui::NativeRepeat {
        match self {
            Press::X11Repeat => gpui::NativeRepeat::Yes,
            Press::WorkedOut => gpui::NativeRepeat::WorkedOut,
            Press::SeemsTo => gpui::NativeRepeat::SeemsTo,
            Press::New | Press::Repeat => gpui::NativeRepeat::No,
        }
    }
}

fn send(
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
    event: KeyDownEvent,
    press: Press,
) -> bool {
    let event = PlatformInput::KeyDown(KeyDownEvent {
        is_held: matches!(press, Press::Repeat),
        ..event
    });
    gpui::note_key_repeats(!matches!(press, Press::New));
    let left = window
        .update(cx, |_, window, cx| {
            gpui::dispatch_native_key(press.native(), Vec::new(), || {
                window.dispatch_event(event, cx).propagate
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    left
}

fn key(browser: &Browser, cx: &mut TestAppContext, keys: &'static str, press: Press) -> bool {
    key_in(browser.handle.into(), cx, keys, press)
}

fn key_in(
    window: AnyWindowHandle,
    cx: &mut TestAppContext,
    keys: &'static str,
    press: Press,
) -> bool {
    let event = KeyDownEvent {
        keystroke: Keystroke::parse(keys).expect("keys"),
        is_held: false,
        prefer_character_input: false,
    };
    send(window, cx, event, press)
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
fn a_sidebar_shortcut_held_in_another_ardia_window_counts_once_per_press(cx: &mut TestAppContext) {
    let keys = if Platform::current().is_mac() {
        "cmd-s"
    } else {
        "ctrl-s"
    };
    for kind in LISTENING.into_iter().chain([UtilityWindowKind::Settings]) {
        let browser = Browser::open(cx);
        finish_setup(&browser.host);
        let window = open(kind, &browser.host, cx);
        let mut expected = hides_the_sidebar(&browser);
        for _ in 0..2 {
            expected = !expected;
            for press in [Press::New, Press::Repeat, Press::X11Repeat, Press::Repeat] {
                key_in(window, cx, keys, press);
                assert_eq!(hides_the_sidebar(&browser), expected, "{kind:?}, {press:?}");
            }
        }
        window
            .update(cx, |_, window, _| window.remove_window())
            .expect("still open");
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
fn a_click_on_the_sidebar_button_counts_while_a_key_is_held(cx: &mut TestAppContext) {
    let browser = Browser::open_on(cx, Platform::Linux);
    let before = hides_the_sidebar(&browser);
    gpui::note_key_repeats(true);
    browser
        .handle
        .update(cx, |view, window, cx| {
            view.handle(crate::msg::Msg::command("toggleSidebar"), window, cx)
        })
        .expect("the window is open");
    assert!(gpui::key_repeats(), "the click says nothing about the key");
    gpui::note_key_repeats(false);
    cx.run_until_parked();
    assert_eq!(hides_the_sidebar(&browser), !before);
}

#[gpui::test]
fn a_repeat_only_worked_out_from_timestamps_may_be_a_tap_so_it_counts(cx: &mut TestAppContext) {
    if Platform::current().is_mac() {
        return;
    }
    let browser = Browser::open_on(cx, Platform::Linux);
    let mut expected = hides_the_sidebar(&browser);
    for press in [
        Press::New,
        Press::WorkedOut,
        Press::SeemsTo,
        Press::New,
        Press::SeemsTo,
        Press::WorkedOut,
    ] {
        key(&browser, cx, "ctrl-s", press);
        expected = !expected;
        assert_eq!(hides_the_sidebar(&browser), expected, "{press:?}");
    }
    key(&browser, cx, "ctrl-s", Press::X11Repeat);
    assert_eq!(hides_the_sidebar(&browser), expected, "this one is certain");
}
