use super::*;
use crate::actions::pin_homes::same_address;

pub(super) fn outlives_its_pin(w: &BrowserWindow, t: &Tab) -> bool {
    let shown = w.active_tab_ids.values().any(|active| *active == t.id);
    let off_screen_copy =
        matches!(t.page.kind, PageKind::Frozen { .. }) && t.profile_id != w.profile_id;
    t.page.has_page() || (shown && !off_screen_copy)
}

fn holds_address(tab: &Tab) -> bool {
    !crate::tabs::is_blank_address(&tab.url) && !crate::tabs::is_new_tab_url(&tab.url)
}

fn was_opened(tab: &Tab) -> bool {
    tab.page.wake.is_some() || tab.last_active_at > tab.created_at
}

fn is_untouched(tab: &Tab) -> bool {
    let home = tab.pinned_url.as_deref();
    !was_opened(tab) && home.is_some_and(|home| same_address(home, &tab.url))
}

impl Tx<'_> {
    pub(in crate::actions) fn closing_page(&self, tab: &Arc<Tab>) -> Arc<Tab> {
        let own_page = holds_address(tab);
        if own_page && (was_opened(tab) || tab.page.has_page())
            || !self.s.in_pinned_container(tab.id.as_str())
        {
            return Arc::clone(tab);
        }
        let (staying, leaving): (Vec<_>, Vec<_>) = self
            .s
            .tabs
            .values()
            .filter(|t| t.id != tab.id && t.pin_key() == tab.pin_key())
            .filter(|t| t.profile_id == tab.profile_id && holds_address(t))
            .filter(|t| self.s.in_pinned_container(t.id.as_str()))
            .filter_map(|t| Some((self.s.windows.get(&t.window_id)?, t)))
            .filter(|(w, _)| w.kind == WindowKind::Main)
            .partition(|(w, t)| outlives_its_pin(w, t));
        leaving
            .into_iter()
            .map(|(_, t)| t)
            .filter(|t| !own_page || (was_opened(t) && same_address(&t.url, &tab.url)))
            .filter(|t| !staying.iter().any(|(_, s)| same_address(&s.url, &t.url)))
            .max_by_key(|t| (was_opened(t), t.last_active_at))
            .map_or_else(|| Arc::clone(tab), Arc::clone)
    }

    fn end_of_pins(&self, window: &WindowId, profile: &ProfileId) -> usize {
        let order = self.s.windows.get(window).map_or(&[][..], |w| &w.tab_ids);
        let tabs = order.iter().filter_map(|id| self.s.tabs.get(id));
        tabs.filter(|t| t.profile_id == *profile && self.s.in_pinned_container(t.id.as_str()))
            .count()
    }

    pub(in crate::actions) fn record_dropped_copies(
        &mut self,
        prev: &BrowserState,
        authored: &BrowserState,
    ) {
        if Arc::ptr_eq(&self.s.tabs, &authored.tabs) {
            return;
        }
        let mut dropped: Vec<Arc<Tab>> = authored
            .tabs
            .values()
            .filter(|tab| !self.s.tabs.contains_key(&tab.id) && prev.tabs.contains_key(&tab.id))
            .filter(|tab| holds_address(tab))
            .cloned()
            .collect();
        if dropped.is_empty() {
            return;
        }
        dropped.sort_by_key(|t| std::cmp::Reverse((was_opened(t), t.last_active_at)));
        let keys: HashSet<&str> = dropped.iter().map(|tab| tab.pin_key()).collect();
        let ids: HashSet<&TabId> = dropped.iter().map(|tab| &tab.id).collect();
        let closed = &self.s.closed;
        let in_closed_group = |tab: &Tab| {
            let key = tab.history_key();
            let groups = closed.groups.iter().chain(&closed.deleted_groups);
            groups
                .filter(|g| g.closed_at == self.now)
                .filter_map(|g| g.tab_ids.as_ref())
                .any(|pages| pages.iter().any(|page| page == key.as_str()))
        };
        let mut kept: Vec<(Arc<Tab>, Arc<Tab>)> = prev
            .tabs
            .values()
            .filter(|t| keys.contains(t.pin_key()))
            .filter(|t| !ids.contains(&t.id) || in_closed_group(t))
            .map(|t| {
                (
                    Arc::clone(t),
                    Arc::clone(self.s.tabs.get(&t.id).unwrap_or(t)),
                )
            })
            .collect();
        let is_copy = |a: &Tab, b: &Tab| {
            a.pin_key() == b.pin_key()
                && (a.profile_id == b.profile_id
                    || crate::pin_share::top_apps_shared(prev, &a.profile_id, &b.profile_id))
        };
        let mut lost = Vec::new();
        for tab in dropped {
            let untouched = is_untouched(&tab) && is_untouched(&prev.tabs[&tab.id]);
            let keeps_page = |copy: &Tab| {
                same_address(&copy.url, &tab.url) || (untouched && holds_address(copy))
            };
            let mut copies = kept.iter().filter(|(was, _)| is_copy(was, &tab));
            if !copies.any(|(_, copy)| keeps_page(copy)) {
                kept.push((Arc::clone(&tab), Arc::clone(&tab)));
                lost.push(tab);
            }
        }
        let batch = (lost.len() > 1).then(|| self.ids.next("batch"));
        let mut entries = Vec::new();
        for tab in &lost {
            let at = self.end_of_pins(&tab.window_id, &tab.profile_id);
            let mut entry = self.closed_entry_at(tab, batch.as_deref(), false, at, Some(at));
            entry.tab.pin = None;
            entry.tab.pinned_url = None;
            entry.tab.pinned_favicon = None;
            entries.push(entry);
        }
        if !entries.is_empty() {
            let now = self.now;
            let closed = self.closed_mut();
            let earlier = closed.tabs.iter().rposition(|c| c.closed_at != now);
            let asked = closed.tabs.split_off(earlier.map_or(0, |at| at + 1));
            closed.push_tabs(entries.into_iter().rev().chain(asked));
        }
    }
}
