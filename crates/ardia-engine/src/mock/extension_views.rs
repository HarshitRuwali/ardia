use super::*;

impl MockBrowserEngine {
    pub fn set_extension_popup(&self, extension_id: &str, url: Option<&str>) {
        let mut state = self.state.lock();
        match url {
            Some(url) => state
                .extension_popups
                .insert(extension_id.to_owned(), url.to_owned()),
            None => state.extension_popups.remove(extension_id),
        };
    }

    pub fn set_extension_views_unsupported(&self, unsupported: bool) {
        self.state.lock().no_extension_views = unsupported;
    }

    pub fn set_side_panel_on_action_click(&self, extension_id: &str, opens: bool) {
        let mut state = self.state.lock();
        if opens {
            state
                .side_panels_on_action_click
                .insert(extension_id.to_owned());
        } else {
            state.side_panels_on_action_click.remove(extension_id);
        }
    }

    pub fn set_tab_has_side_panels(&self, tab: EngineTabId, has: bool) {
        let mut state = self.state.lock();
        if has {
            state.tabs_without_side_panels.remove(&tab);
        } else {
            state.tabs_without_side_panels.insert(tab);
        }
    }
}
