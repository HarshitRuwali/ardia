use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PanelOffers {
    pub keyword_scopes: bool,
    pub hidden_tabs: bool,
}

impl Default for PanelOffers {
    fn default() -> Self {
        PanelOffers {
            keyword_scopes: true,
            hidden_tabs: false,
        }
    }
}

pub(super) fn show_hidden_tabs_action(
    state: &BrowserState,
    window: &str,
    shows_hidden_tabs: bool,
) -> Option<CommandAction> {
    let hidden = state.hidden_tabs_in(window).len();
    if !shows_hidden_tabs || hidden == 0 {
        return None;
    }
    let id = Command::ShowHiddenTabs.id();
    Some(CommandAction {
        id: id.to_owned(),
        title: format!(
            "{} ({hidden})",
            Command::ShowHiddenTabs.spec().command_bar_title(None)
        ),
        keywords: keyword_strings(id),
        hint: None,
        icon: spec_symbol(Command::ShowHiddenTabs, None),
    })
}

impl CommandPanel {
    pub(super) fn sync_show_hidden_tabs_action(&mut self, state: &BrowserState, window: &WindowId) {
        let id = Command::ShowHiddenTabs.id();
        let wanted = state
            .window(window.as_str())
            .and_then(|_| show_hidden_tabs_action(state, window.as_str(), self.offers.hidden_tabs))
            .map(|row| CommandAction {
                hint: keybindings::hint(state, id),
                ..row
            });
        let at = self.actions.iter().position(|row| row.action().id == id);
        if at.map(|at| &self.actions[at].action().title) == wanted.as_ref().map(|row| &row.title) {
            return;
        }
        match (at, wanted.map(PreparedAction::new)) {
            (Some(at), Some(row)) => self.actions[at] = row,
            (Some(at), None) => {
                self.actions.remove(at);
            }
            (None, Some(row)) => self.actions.push(row),
            (None, None) => {}
        }
    }
}
