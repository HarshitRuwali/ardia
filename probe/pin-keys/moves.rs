
const DIFF: &[usize] = &[0, 0, 0, 1, 1, 2, 2, 3, 4, 4, 5, 6, 7, 8, 8, 9, 10, 10, 12, 13, 15, 15, 15, 16, 16, 17, 17, 17, 18, 18, 18, 18, 19, 20, 20, 20, 20, 20, 20, 20, 20];
fn seen_tabs(s: &BrowserState) -> Vec<TabId> {
    crate::adapters::pinned::main_windows(s).iter().flat_map(|w| w.tab_ids.clone()).filter(|t| s.tabs[t].profile_id == p() && !s.tabs[t].url.contains("filler")).collect()
}
fn pair_first(row: bool) -> Fleet {
    let (first, second) = (tmp(), tmp());
    let (a, b, c) = (mac("pc-a"), mac("pc-b"), mac("pc-c"));
    for m in [&a, &b, &c] { wire(m); }
    set_up(&a, row); set_up(&b, row);
    open_win(&c.store, &p(), Some("https://filler.example/"));
    let path = pstr(first.path());
    b.engine.turn_on(&path).unwrap(); b.cycles(2);
    c.engine.enter_phrase(&path, &b.words()).unwrap();
    for _ in 0..4 { c.cycles(1); b.cycles(1); }
    b.engine.stop(false); c.engine.stop(false);
    let path = pstr(second.path());
    a.engine.turn_on(&path).unwrap(); a.cycles(2);
    b.engine.enter_phrase(&path, &a.words()).unwrap();
    for _ in 0..4 { a.cycles(1); b.cycles(1); }
    c.engine.enter_phrase(&path, &a.words()).unwrap();
    let f = Fleet { m: [a, b, c], _d: [first, second] };
    f.sync(4);
    f
}
fn copies(s: &BrowserState) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for t in seen_tabs(s) { *out.entry(s.tabs[&t].pin_home().to_owned()).or_default() += 1; }
    out
}
fn differ(seed: u64) -> String {
    let mut r = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
    for _ in 0..6 { r.n(2); }
    let (row, kind, open) = (r.n(2) == 0, r.n(3), r.n(3) != 0);
    let f = if kind == 0 { fleet(row, r.n(3) == 0, r.n(4) != 0) } else { pair_first(row) };
    if open { f.ot(); }
    let others: Vec<ProfileId> = f.m.iter().map(|m| super::rebase_tests::create_profile(&m.store, "Other")).collect();
    let mut broke = 99usize;
    if r.n(2) == 0 { other_window(&f.m[r.n(3)]); }
    for m in &f.m { for u in ALL { if r.n(2) == 0 { load(m, u); } } }
    f.sync(3);
    let mut offline = [false; 3];
    let (mut unpinned, mut closed): (BTreeSet<String>, BTreeSet<String>) = Default::default();
    let (mut lost, mut gone, mut shared) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    let mut most = 0usize;
    let (mut first_loss, mut given) = (99usize, 99usize);
    let started: Vec<String> = f.m.iter().map(|m| pins(&m.store.snapshot()).into_iter().map(|u| u.trim_start_matches("https://").trim_end_matches(".example/").to_owned()).collect::<Vec<_>>().join("+")).collect();
    let mut log = Vec::new();
    let steps = 4 + r.n(12);
    for step in 0..=steps {
        let (op, d, a, b) = (DIFF[r.n(DIFF.len())], r.n(3), r.n(64), r.n(64));
        let m = &f.m[d];
        let s = m.store.snapshot();
        let mem = members(&s);
        let tabs = seen_tabs(&s);
        let pinned: Vec<TabId> = tabs.iter().filter(|t| s.tabs[*t].pin.is_some() || mem.contains(*t)).cloned().collect();
        let loose: Vec<TabId> = tabs.iter().filter(|t| !pinned.contains(t)).cloned().collect();
        let home = |t: &TabId| s.tabs[t].pin_home().to_owned();
        let go = |a: Action| m.store.dispatch(a).is_ok();
        if step == steps { offline = [false; 3]; }
        else { match op {
            0 => if let Some(t) = at(&pinned, a) { unpinned.insert(home(&t)); log.push(format!("unpin {d} {}", home(&t))); if mem.contains(&t) { go(Action::RemoveFromGroups { tabs: vec![t] }); } else { go(Action::SetPin { tab: t, pin: None }); } },
            1 => if let Some(t) = at(&loose, a) { unpinned.remove(&home(&t)); closed.remove(&home(&t)); log.push(format!("pin {d} {}", home(&t))); go(Action::SetPin { tab: t, pin: Some(if b % 2 == 0 { TabPin::TILE } else { TabPin::Row }) }); },
            2 => if let Some(t) = at(&loose, a) { closed.insert(home(&t)); closed.insert(s.tabs[&t].url.clone()); log.push(format!("close {d} {}", home(&t))); go(Action::CloseTabs { tabs: vec![t], last_closes_window: false }); },
            3 => { let before: BTreeSet<TabId> = s.tabs.keys().cloned().collect(); if go(Action::ReopenClosed { window: None }) { let n = m.store.snapshot(); for t in n.tabs.values().filter(|t| !before.contains(&t.id)) { closed.remove(t.pin_home()); closed.remove(&t.url); log.push(format!("reopen {d} {}", t.pin_home())); } } },
            4 | 5 => { offline[d] = !offline[d]; log.push(format!("offline {d} {}", offline[d])); }
            6 | 7 => if let Some(t) = at(&pinned, a) { let to = format!("https://moved{}.example/", b % 2); log.push(format!("rename {d} {} {to}", home(&t))); unpinned.insert(home(&t)); go(Action::ActivateTab { tab: t.clone() }); go(Action::UpdatePage { tab: t.clone(), update: PageUpdate { url: Some(to.clone()), ..PageUpdate::default() } }); go(Action::SetPinnedUrl { tab: t, url: Some(to.clone()) }); unpinned.remove(&to); },
            8 => if let Some(t) = at(&loose, a) { unpinned.remove(&home(&t)); log.push(format!("folder {d} {}", home(&t))); go(Action::GroupTabs { tabs: vec![t], name: "Made".into(), pinned: true }); },
            9 => { let mut g: Vec<_> = s.groups.values().filter(|g| g.pinned && !g.tab_ids.is_empty()).map(|g| (tabs.iter().position(|t| *t == g.tab_ids[0]), g.id.clone())).collect(); g.sort(); if let Some((_, g)) = at(&g, a) { for t in &s.groups[&g].tab_ids { unpinned.insert(home(t)); } log.push(format!("ungroup {d}")); go(Action::Ungroup { group: g }); } },
            10 | 11 => if let Some(t) = at(&tabs, a) { log.push(format!("show {d} {}", home(&t))); go(Action::ActivateTab { tab: t }); },
            12 => { log.push(format!("window {d}")); other_window(m); }
            13 | 14 => { let plain: Vec<_> = loose.iter().filter(|t| s.tabs[*t].page.has_page()).cloned().collect(); if let Some(t) = at(&plain, a) { log.push(format!("go {d} {}", home(&t))); go(Action::UpdatePage { tab: t, update: PageUpdate { url: Some(format!("https://walk{}.example/", b % 2)), ..PageUpdate::default() } }); } },
            15 => if let Some(t) = at(&pinned, a) { unpinned.insert(home(&t)); log.push(format!("away {d} {}", home(&t))); go(Action::MoveTabsToProfile { tabs: vec![t], profile: others[d].clone(), before: None, background: b % 2 == 0 }); },
            16 | 17 | 18 => {
                let from = if op == 17 { p() } else { others[d].clone() };
                let order: Vec<TabId> = crate::adapters::pinned::main_windows(&s).iter().flat_map(|w| w.tab_ids.clone()).collect();
                let there: Vec<TabId> = order.iter().filter(|t| s.tabs[*t].profile_id == from).cloned().collect();
                if op == 16 {
                    if let Some(t) = at(&there, a) {
                        let mut tabs = vec![t.clone()];
                        if let Some(u) = at(&there, b) { if u != t && s.tabs[&u].window_id == s.tabs[&t].window_id { tabs.push(u); } }
                        log.push(format!("folder there {d} {}", tabs.iter().map(&home).collect::<Vec<_>>().join("+")));
                        go(Action::GroupTabs { tabs, name: "Moved".into(), pinned: b % 4 != 0 });
                    }
                } else {
                    let mut g: Vec<_> = s.groups.values().filter(|g| g.profile_id == from && g.parent_id.is_none() && !g.tab_ids.is_empty()).map(|g| (order.iter().position(|t| *t == g.tab_ids[0]), g.id.clone())).collect();
                    g.sort();
                    if let Some((_, g)) = at(&g, a) {
                        let g = s.groups[&g].clone();
                        for t in &g.tab_ids { if op == 17 { unpinned.insert(home(t)); } else if g.pinned { unpinned.remove(&home(t)); } }
                        let to = if op == 17 { others[d].clone() } else { p() };
                        let want: BTreeSet<TabId> = g.tab_ids.iter().cloned().collect();
                        log.push(format!("folder {d} {} {} pinned {}", if op == 17 { "away" } else { "back" }, g.tab_ids.iter().map(&home).collect::<Vec<_>>().join("+"), g.pinned));
                        if go(Action::MoveGroupToProfile { group: g.id.clone(), profile: to.clone(), background: b % 2 == 0, place: None }) {
                            let n = m.store.snapshot();
                            let whole = n.groups.values().any(|x| x.profile_id == to && x.pinned == g.pinned && x.tab_ids.iter().cloned().collect::<BTreeSet<_>>() == want);
                            if !whole { broke = broke.min(step); }
                        }
                    }
                }
            }
            19 => { let there: Vec<TabId> = crate::adapters::pinned::main_windows(&s).iter().flat_map(|w| w.tab_ids.clone()).filter(|t| s.tabs[t].profile_id == others[d]).collect(); if let Some(t) = at(&there, a) { unpinned.remove(&home(&t)); log.push(format!("back {d} {}", home(&t))); go(Action::MoveTabsToProfile { tabs: vec![t], profile: p(), before: None, background: b % 2 == 0 }); } }
            _ => log.push("sync".into()),
        } }
        if op < 20 && step < steps { continue; }
        let was: Vec<BTreeSet<String>> = f.m.iter().map(|m| { let s = m.store.snapshot(); seen_tabs(&s).iter().filter(|t| s.tabs[*t].page.has_page()).map(|t| s.tabs[t].url.clone()).collect() }).collect();
        let pinned_was: Vec<BTreeSet<String>> = f.m.iter().map(|m| pins(&m.store.snapshot())).collect();
        for _ in 0..if step == steps { 8 } else { 3 } { for i in [2usize, 1, 0, 1] { if !offline[i] { f.m[i].cycles(1); } } }
        for (i, m) in f.m.iter().enumerate() {
            let s = m.store.snapshot();
            let here: BTreeSet<String> = s.tabs.values().flat_map(|t| [t.url.clone(), t.pin_home().to_owned()]).collect();
            for u in &was[i] { if !here.contains(u) && !closed.contains(u) { gone.insert(u.clone()); } }
            let have = pins(&s);
            for u in &pinned_was[i] { if !have.contains(u) && !unpinned.contains(u) && !closed.contains(u) { lost.insert(u.clone()); } }
            for (k, _) in key_faults(&s) { shared.insert(k); }
            for u in &pinned_was[i] { if !have.contains(u) && !unpinned.contains(u) && !closed.contains(u) { first_loss = first_loss.min(step); } }
            for u in &was[i] { if !here.contains(u) && !closed.contains(u) { first_loss = first_loss.min(step); } }
            most = most.max(copies(&s).values().copied().max().unwrap_or(0));
        }
        let mut across: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (i, m) in f.m.iter().enumerate() { if offline[i] { continue; } let s = m.store.snapshot(); for t in seen_tabs(&s) { let t = &s.tabs[&t]; if t.pin.is_none() && !members(&s).contains(&t.id) { across.entry(t.pin_key().to_owned()).or_default().insert(t.pin_home().to_owned()); } } }
        if across.values().any(|v| v.len() > 1) { given = given.min(step); }
    }
    let ends: Vec<String> = f.m.iter().map(|m| copies(&m.store.snapshot()).iter().map(|(u, n)| format!("{}={n}", u.trim_start_matches("https://").trim_end_matches(".example/"))).collect::<Vec<_>>().join(",")).collect();
    let every = |f: &Fleet| -> usize { f.m.iter().map(|m| m.store.snapshot().tabs.values().filter(|t| !t.url.contains("filler")).count()).sum() };
    let end: usize = every(&f); let _: usize = f.m.iter().map(|m| seen_tabs(&m.store.snapshot()).len()).sum();
    f.sync(4);
    let again: usize = every(&f);
    format!("KP D {seed}\t{kind}{}\t{lost:?}\t{gone:?}\t{shared:?}\t{most}\t{end}\t{}\t{}\t{first_loss}\t{broke}\t{}\t{}", if open { "o" } else { "" }, if end == again { "still" } else { "moves" }, ends.join(" / "), started.join(" / "), log.join("; "))
}
#[test]
fn kp_diff() {
    std::panic::set_hook(Box::new(|_| {}));
    let start = std::time::Instant::now();
    let part: u64 = std::env::var("KP_PART").unwrap().parse().unwrap();
    let mut lines: Vec<String> = (part * 3_000 + 1..=(part + 1) * 3_000).into_par_iter().map(|seed| quiet(|| differ(seed)).unwrap_or(format!("KP D {seed}\tPANIC"))).collect();
    lines.sort();
    lines.push(format!("KP DONE in {:?}", start.elapsed()));
    std::fs::create_dir_all("/tmp/kp").unwrap();
    std::fs::write("/tmp/kp/out.txt", lines.join("\n")).unwrap();
}
