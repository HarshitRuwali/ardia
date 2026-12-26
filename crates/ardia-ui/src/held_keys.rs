use ardia_state::commands::Command;
use gpui::{AnyWindowHandle, App, InputPreference, Subscription};

use crate::keybindings::{CloseWhenReleased, RunCommand};

pub fn runs_once_per_press(id: &str) -> bool {
    id == Command::SearchWithLittleArdia.key()
}

pub fn ignore_repeats_of_toggles(cx: &mut App) {
    cx.intercept_keystrokes(|event, _, cx| {
        if !event.is_held || event.input_preference == InputPreference::CharacterInput {
            return;
        }
        let pressed = std::slice::from_ref(&event.keystroke);
        let (bindings, _) = cx
            .key_bindings()
            .borrow()
            .bindings_for_input(pressed, &event.context_stack);
        let toggles = bindings
            .first()
            .map(|binding| binding.action().as_any())
            .is_some_and(|action| {
                action.is::<CloseWhenReleased>()
                    || action
                        .downcast_ref::<RunCommand>()
                        .is_some_and(|run| runs_once_per_press(&run.id))
            });
        if toggles {
            cx.stop_propagation();
        }
    })
    .detach();
}

pub(crate) fn ignore_key_held_since_before(bar: AnyWindowHandle, cx: &mut App) -> Subscription {
    let mut held_since_before = true;
    cx.intercept_keystrokes(move |event, window, cx| {
        if window.window_handle() != bar || event.keystroke.is_modifier_key() {
            return;
        }
        held_since_before &= event.is_held;
        if held_since_before {
            cx.stop_propagation();
        }
    })
}
