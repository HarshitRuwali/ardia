use ardia_state::Action;
use gpui::{Context, Window};

use crate::host::HostCommand;
use crate::window::browser_window::BrowserWindowView;

impl BrowserWindowView {
    pub(super) fn move_tab_by(&mut self, delta: i32, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let Some(order) = self
            .state
            .window(self.window_id.as_str())
            .map(|w| w.tab_ids.clone())
        else {
            return;
        };
        let Some(at) = order.iter().position(|id| *id == tab.id) else {
            return;
        };
        let stops: Vec<usize> = (0..order.len())
            .filter(|i| {
                *i == at
                    || self
                        .state
                        .tab(order[*i].as_str())
                        .is_none_or(|t| t.listed())
            })
            .collect();
        let Some(stop) = stops.iter().position(|i| *i == at) else {
            return;
        };
        let target =
            stops[(stop as i32 + delta).clamp(0, stops.len().saturating_sub(1) as i32) as usize];
        if target != at {
            self.dispatch(
                Action::MoveTab {
                    tab: tab.id.clone(),
                    window: self.window_id.clone(),
                    index: target,
                },
                window,
                cx,
            );
        }
    }

    pub(super) fn show_hidden_tabs(&mut self) {
        let hidden = self.state.hidden_tabs_in(self.window_id.as_str());
        if !hidden.is_empty() && self.host.shows_hidden_tabs() {
            ardia_telemetry::counts::count("show_hidden_tabs_used");
            self.host.send(HostCommand::ShowHiddenTabs(hidden));
        }
    }
}
