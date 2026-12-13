use super::*;

impl Tx<'_> {
    pub(super) fn hiding_extension_of(update: &PageUpdate) -> Option<Option<String>> {
        match update.hidden_by_extension {
            Some(true) => Some(crate::tabs::extension_id(
                update.hiding_extension.as_deref(),
            )),
            Some(false) => Some(None),
            None => None,
        }
    }

    pub(super) fn refills_over(t: &Tab, profile: &ProfileId) -> bool {
        t.profile_id == *profile && !t.page.is_asleep() && !t.live.hide.hidden
    }

    pub(super) fn deselect_hidden(
        &mut self,
        window: &WindowId,
        id: &TabId,
    ) -> Result<(), ActionError> {
        if self
            .s
            .windows
            .get(window)
            .is_some_and(|w| w.chrome.selection.contains(id))
        {
            self.edit_window(window, Topics::CHROME, |w| {
                w.chrome.selection.retain(|t| t != id);
                if w.chrome.selection_anchor.as_ref() == Some(id) {
                    w.chrome.selection_anchor = None;
                }
            })?;
        }
        Ok(())
    }

    pub(super) fn hide_restored_at_load(&mut self) {
        let saved: Vec<TabId> = self
            .s
            .tabs
            .values()
            .filter(|t| t.hiding_extension.is_some())
            .map(|t| t.id.clone())
            .collect();
        for id in &saved {
            let pinned = self.s.tabs[id].pin.is_some() || self.s.in_pinned_container(id.as_str());
            if let Some(t) = self.tab_mut(id) {
                t.hiding_extension =
                    crate::tabs::extension_id(t.hiding_extension.as_deref()).filter(|_| !pinned);
                t.live.hide.hidden = t.hiding_extension.is_some();
                t.live.hide.awaiting_rehide = t.live.hide.hidden;
            }
        }
        if saved.is_empty() {
            return;
        }
        let windows: Vec<WindowId> = self.s.windows.keys().cloned().collect();
        for window in &windows {
            self.pick_visible_active_at_load(window);
        }
        let in_view: Vec<TabId> = self
            .s
            .windows
            .values()
            .filter_map(|w| w.active_tab())
            .filter_map(|active| self.s.split_of(active.as_str()))
            .flat_map(|split| split.tab_ids())
            .filter(|pane| self.s.tabs.get(pane).is_some_and(|t| t.live.hide.hidden))
            .collect();
        for pane in &in_view {
            if let Some(t) = self.tab_mut(pane) {
                t.hiding_extension = None;
                t.live.hide.hidden = false;
                t.live.hide.awaiting_rehide = false;
            }
        }
    }

    fn pick_visible_active_at_load(&mut self, window: &WindowId) {
        let Some(w) = self.s.windows.get(window).cloned() else {
            return;
        };
        for (profile, active) in &w.active_tab_ids {
            if self.s.tabs.get(active).is_none_or(|t| t.listed()) {
                continue;
            }
            let order: Vec<&TabId> = w
                .tab_ids
                .iter()
                .filter(|t| {
                    self.s
                        .tabs
                        .get(*t)
                        .is_some_and(|t| &t.profile_id == profile)
                })
                .collect();
            let at = order.iter().position(|t| *t == active).unwrap_or(0);
            let nearest = (1..=order.len())
                .flat_map(|step| [at.checked_add(step), at.checked_sub(step)])
                .flatten()
                .filter_map(|i| order.get(i))
                .find(|t| self.s.tabs[**t].listed())
                .map(|t| (*t).clone());
            match nearest {
                Some(next) => {
                    if let Some(w) = self.window_mut(window) {
                        w.active_tab_ids.insert(profile.clone(), next);
                    }
                }
                None if *profile == w.profile_id => {
                    let _ = self.new_tab(window, NewTab::default());
                }
                None => {
                    if let Some(w) = self.window_mut(window) {
                        w.active_tab_ids.shift_remove(profile);
                    }
                }
            }
        }
    }
}
