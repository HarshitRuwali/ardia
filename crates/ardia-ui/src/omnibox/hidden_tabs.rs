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
        hint: keybindings::hint(state, id),
        icon: spec_symbol(Command::ShowHiddenTabs, None),
    })
}

impl CommandPanel {
    pub(super) fn sync_show_hidden_tabs_action(&mut self, state: &BrowserState, window: &WindowId) {
        let wanted = state
            .window(window.as_str())
            .and_then(|_| show_hidden_tabs_action(state, window.as_str(), self.offers.hidden_tabs));
        let id = Command::ShowHiddenTabs.id();
        let at = self.actions.iter().position(|row| row.id == id);
        if at.map(|at| &self.actions[at].title) == wanted.as_ref().map(|row| &row.title) {
            return;
        }
        let actions = Arc::make_mut(&mut self.actions);
        match (at, wanted) {
            (Some(at), Some(row)) => actions[at] = row,
            (Some(at), None) => {
                actions.remove(at);
            }
            (None, Some(row)) => actions.push(row),
            (None, None) => {}
        }
    }
}
