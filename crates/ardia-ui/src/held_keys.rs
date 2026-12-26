use ardia_state::commands::Command;
use gpui::{Action, AnyWindowHandle, App, InputPreference, Subscription};

use crate::keybindings::{RunCommand, RunReservedCommand};

pub fn runs_once_per_press(id: &str) -> bool {
    matches!(
        Command::from_key(id),
        Some(Command::SearchWithLittleArdia | Command::ToggleSidebar)
    )
}

fn command_id(action: &dyn Action) -> Option<&str> {
    let action = action.as_any();
    let run = action.downcast_ref::<RunCommand>().map(|run| &run.id);
    let reserved = || {
        action
            .downcast_ref::<RunReservedCommand>()
            .map(|run| &run.id)
    };
    run.or_else(reserved).map(|id| id.as_ref())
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
            .and_then(|binding| command_id(binding.action()))
            .is_some_and(runs_once_per_press);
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
