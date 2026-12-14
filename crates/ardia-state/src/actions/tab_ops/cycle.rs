use super::*;

impl Tx<'_> {
    pub(in crate::actions) fn cycle(
        &mut self,
        window: &WindowId,
        delta: i32,
    ) -> Result<(), ActionError> {
        let w = self.require_window(window)?;
        let active = w.active_tab().cloned();
        let eligible = |t: &Tab| Some(&t.id) == active.as_ref() || t.listed();
        let rows: Vec<TabId> = self
            .numbered_tabs(window, &eligible)
            .into_iter()
            .filter(|t| self.s.tabs.contains_key(t))
            .collect();
        let owners = self.collapsed_owners(window);
        let newest = |group: &GroupId| {
            self.s.groups.get(group).and_then(|g| {
                g.tab_ids
                    .iter()
                    .filter(|t| owners.get(*t) == Some(group))
                    .filter_map(|t| self.s.tabs.get(t))
                    .filter(|t| eligible(t))
                    .fold(None::<&Arc<Tab>>, |best, t| match best {
                        Some(b) if t.last_active_at <= b.last_active_at => Some(b),
                        _ => Some(t),
                    })
                    .map(|t| t.id.clone())
            })
        };
        let mut stops: Vec<TabId> = Vec::with_capacity(rows.len());
        let mut stops_seen: HashSet<TabId> = HashSet::with_capacity(rows.len());
        let mut groups_seen: HashSet<&GroupId> = HashSet::new();
        for id in &rows {
            let Some(owner) = owners.get(id) else {
                if stops_seen.insert(id.clone()) {
                    stops.push(id.clone());
                }
                continue;
            };
            if !groups_seen.insert(owner) {
                continue;
            }
            let stop = active
                .clone()
                .filter(|a| owners.get(a) == Some(owner))
                .or_else(|| newest(owner));
            if let Some(stop) = stop
                && stops_seen.insert(stop.clone())
            {
                stops.push(stop);
            }
        }
        if stops.is_empty() {
            return Ok(());
        }
        let len = stops.len() as i64;
        let next = match active
            .as_ref()
            .and_then(|a| stops.iter().position(|t| t == a))
        {
            Some(at) => (at as i64 + i64::from(delta)).rem_euclid(len),
            None if delta > 0 => 0,
            None => len - 1,
        } as usize;
        let next = stops[next].clone();
        if Some(&next) != active.as_ref() {
            if self.s.tabs.get(&next).is_some_and(|t| {
                t.page.is_asleep() || crate::pin_share::is_page_unloaded(self.s, &t.id)
            }) {
                self.out.counts.push(("tab_steps_to_unloaded", 1));
            }
            self.switch_to(&next);
        }
        Ok(())
    }
}
