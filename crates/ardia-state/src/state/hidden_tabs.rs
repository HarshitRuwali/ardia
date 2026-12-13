use super::*;

impl BrowserState {
    pub fn listed_tab_count(&self, ids: &[TabId]) -> usize {
        ids.iter()
            .filter(|id| self.tabs.get(*id).is_some_and(|t| t.listed()))
            .count()
    }

    pub fn hidden_tabs_in(&self, window: &str) -> Vec<TabId> {
        self.view_tabs(window, None)
            .into_iter()
            .filter(|t| t.live.hide.hidden)
            .map(|t| t.id.clone())
            .collect()
    }
}
