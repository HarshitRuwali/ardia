use ardia_state::commands::Command;
use gpui::{Action, App, InputPreference};

use crate::keybindings::{RunCommand, RunReservedCommand};

pub fn runs_once_per_press(id: &str) -> bool {
    Command::from_key(id) == Some(Command::ToggleSidebar)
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
        if !gpui::this_key_repeats() || event.input_preference == InputPreference::CharacterInput {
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
