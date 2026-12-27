#[allow(clippy::all)]
pub(crate) fn key_faults(s: &BrowserState) -> std::collections::BTreeSet<(String, String)> {
    use std::collections::{BTreeMap, BTreeSet};
    let mut out = BTreeSet::new();
    let mut tabs: BTreeMap<(String, String), Vec<(String, bool, String)>> = BTreeMap::new();
    let mut groups = tabs.clone();
    for t in s.tabs.values().filter(|t| !t.live.peek) {
        let Some(w) = s.windows.get(&t.window_id) else { continue };
        if t.profile_id.is_incognito() || w.kind != ardia_state::windows::WindowKind::Main { continue }
        let at = (t.profile_id.to_string(), t.pin_key().to_owned());
        tabs.entry(at).or_default().push((t.window_id.to_string(), s.in_pinned_container(t.id.as_str()), t.pin_home().to_owned()));
    }
    for g in s.groups.values() {
        let at = (g.profile_id.to_string(), g.pin_key().to_owned());
        groups.entry(at).or_default().push((g.window_id.to_string(), g.pinned, g.name.clone()));
    }
    let shared = s.settings.share_tabs_across_windows;
    for (what, map) in [("tab", &tabs), ("folder", &groups)] {
        for ((_, key), all) in map {
            let mut say = |why: &str| { out.insert((format!("{what}: {why}"), key.clone())); };
            let windows: BTreeSet<&String> = all.iter().map(|x| &x.0).collect();
            let pinned = all.iter().filter(|x| x.1).count();
            if windows.len() < all.len() {
                say(match pinned { 0 => "two open in one window", n if n == all.len() => "two pins in one window", _ => "a pin and an open one, one window" });
            }
            if pinned > 0 && pinned < all.len() && windows.len() > 1 { say("a pin and an open one, two windows"); }
            if pinned == 0 && windows.len() > 1 && !shared { say("open in two windows"); }
            let names: BTreeSet<&String> = all.iter().filter(|x| x.1).map(|x| &x.2).collect();
            if names.len() > 1 { say("two pins with different addresses or names"); }
        }
    }
    for (profile, park) in &s.persisted.parked_pins {
        for t in &park.tabs {
            if tabs.contains_key(&(profile.to_string(), t.id.clone())) { out.insert(("tab: parked and live".into(), t.id.clone())); }
        }
        for g in &park.groups {
            if groups.contains_key(&(profile.to_string(), g.id.clone())) { out.insert(("folder: parked and live".into(), g.id.clone())); }
        }
    }
    out
}
