use ardia_engine::{EXTENSION_ACTIVATION, EngineTabId};
use ardia_state::actions::Action;
use ardia_state::windows::WindowKind;
use ardia_state::{BrowserState, WindowId};

use crate::coordinator::{AppCoordinator, LeaveState, ShellEffect};

impl AppCoordinator {
    pub(super) fn on_activation_requested(&self, engine_tab: EngineTabId, reason: &str) {
        if reason != EXTENSION_ACTIVATION {
            let mut bridge = self.bridge.lock();
            if bridge.leave_states.get(&engine_tab) == Some(&LeaveState::Asking) {
                bridge
                    .leave_states
                    .insert(engine_tab, LeaveState::Prompting);
            }
        }
        let Some(tab) = self.state_tab(engine_tab) else {
            return;
        };
        self.dispatch_quietly(Action::ActivateTab { tab: tab.clone() });
        if reason == EXTENSION_ACTIVATION {
            ardia_telemetry::counts::count("extension_tab_activations");
        } else if let Some(window) = self.window_of(&tab) {
            if !self.store.read(|state| focused_already(state, &window)) {
                self.dispatch_quietly(Action::FocusWindow {
                    window: window.clone(),
                });
            }
            self.effect(ShellEffect::FocusWindow { window });
        }
    }
}

fn focused_already(state: &BrowserState, window: &WindowId) -> bool {
    state.focus_order.first() == Some(window)
        && state.window(window.as_str()).is_some_and(|listed| {
            listed.kind != WindowKind::Main
                || listed.profile_id.is_incognito()
                || state.last_profile_id.as_ref() == Some(&listed.profile_id)
        })
}
