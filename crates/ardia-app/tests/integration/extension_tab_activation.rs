use ardia_engine::{EXTENSION_ACTIVATION, EngineEvent};
use ardia_state::WindowId;
use ardia_state::actions::Action;
use ardia_state::windows::WindowKind;

use crate::common::Harness;

fn asked_from_another_window(reason: &str) -> (Harness, WindowId, WindowId) {
    let h = Harness::new("extension-activation");
    let back = h.window();
    let target = h.open(&back, "https://target.example/");
    let browsing = h.open_active("https://browsing.example/");
    h.act(Action::OpenWindow {
        kind: WindowKind::Main,
        profile: None,
        url: Some("https://front.example/".into()),
        frame: None,
    });
    let front = h
        .windows(WindowKind::Main)
        .into_iter()
        .find(|window| *window != back)
        .expect("a second window");
    h.act(Action::FocusWindow {
        window: front.clone(),
    });
    assert_eq!(h.active(&back), browsing);
    assert_eq!(h.state().focus_order.first(), Some(&front));
    h.engine.emit(EngineEvent::ActivationRequested {
        tab: h.live(&target),
        reason: reason.into(),
        from_other_app: false,
    });
    h.pump();
    assert_eq!(h.active(&back), target, "the tab asked for is selected");
    (h, back, front)
}

#[test]
fn an_extension_switches_a_background_window_to_its_tab_without_raising_it() {
    let (h, _, front) = asked_from_another_window(EXTENSION_ACTIVATION);
    assert_eq!(h.state().focus_order.first(), Some(&front));
}

#[test]
fn going_back_to_a_tab_from_picture_in_picture_still_raises_its_window() {
    let (h, back, _) = asked_from_another_window("pictureInPicture");
    assert_eq!(h.state().focus_order.first(), Some(&back));
}
