

#[derive(Clone, Debug)]
struct Step { op: usize, dev: usize, a: usize, b: usize, c: usize }
const OPS: usize = 34;
struct World3 { m: Vec<Mac>, folders: Vec<tempfile::TempDir>, on: Vec<Option<usize>>, layouts: Vec<Vec<ardia_state::saved_layout::SavedLayout>>, _d: Vec<tempfile::TempDir> }
fn tabs_of(s: &BrowserState) -> Vec<TabId> {
    let mut v: Vec<_> = s.tabs.values().filter(|t| t.profile_id == p() && !t.live.peek).collect();
    v.sort_by_key(|t| (t.created_at, t.id.clone()));
    v.into_iter().map(|t| t.id.clone()).collect()
}
fn at<T: Clone>(v: &[T], i: usize) -> Option<T> { if v.is_empty() { None } else { Some(v[i % v.len()].clone()) } }
fn act(w: &mut World3, st: &Step) -> Option<String> {
    let m = &w.m[st.dev % 3];
    let s = m.store.snapshot();
    let mem = members(&s);
    let tabs = tabs_of(&s);
    let pinned: Vec<TabId> = tabs.iter().filter(|t| s.tabs[*t].pin.is_some() || mem.contains(*t)).cloned().collect();
    let mut groups: Vec<_> = s.groups.values().filter(|g| g.profile_id == p()).map(|g| g.id.clone()).collect();
    groups.sort();
    let wins: Vec<_> = crate::adapters::pinned::main_windows(&s).iter().map(|x| x.id.clone()).collect();
    let site = |i: usize| ["https://mail.example/", "https://news.example/", "https://docs.example/", "https://plan.example/"][i % 4].to_owned();
    let sync = |w: &World3| for _ in 0..3 { for i in [2, 1, 0, 1] { w.m[i].cycles(1); } };
    let go = |a: Action| -> Option<String> { let n = format!("{a:?}"); m.store.dispatch(a).ok().map(|_| n.chars().take_while(|c| c.is_alphanumeric()).collect()) };
    match st.op {
        0 | 1 => go(Action::NewTab { window: at(&wins, st.a)?, tab: NewTab { url: Some(site(st.b)), profile: Some(p()), ..NewTab::default() } }),
        2 | 3 => go(Action::SetPin { tab: at(&tabs, st.a)?, pin: Some(if st.b % 2 == 0 { TabPin::TILE } else { TabPin::Row }) }),
        4 | 5 => go(Action::SetPin { tab: at(&pinned, st.a)?, pin: None }),
        6 | 7 => { let mut t = vec![at(&tabs, st.a)?]; if st.c % 2 == 0 { let u = at(&tabs, st.b)?; if !t.contains(&u) { t.push(u); } } go(Action::GroupTabs { tabs: t, name: format!("G{}", st.c % 3), pinned: st.c % 3 != 0 }) }
        8 => go(Action::Ungroup { group: at(&groups, st.a)? }),
        9 | 10 => go(Action::AddToGroup { group: at(&groups, st.a)?, tabs: vec![at(&tabs, st.b)?] }),
        11 => go(Action::RemoveFromGroups { tabs: vec![at(&tabs, st.a)?] }),
        12 => go(Action::MoveTabs { tabs: vec![at(&tabs, st.a)?], window: at(&wins, st.b)?, before: None }),
        13 | 14 => go(Action::CloseTabs { tabs: vec![at(&tabs, st.a)?], last_closes_window: false }),
        15 => go(Action::ReopenClosed { window: at(&wins, st.a) }),
        16 => { if wins.len() > 2 { return None } go(Action::OpenWindow { kind: ardia_state::windows::WindowKind::Main, profile: Some(p()), url: Some(site(st.a)), frame: None }) }
        17 => { if wins.len() < 2 { return None } go(Action::CloseWindow { window: at(&wins, st.a)? }) }
        18 => go(Action::MoveGroup { group: at(&groups, st.a)?, before: None, pinned: st.b % 2 == 0, parent: None }),
        19 => go(Action::DeleteGroup { group: at(&groups, st.a)? }),
        20 => go(Action::MoveGroupToWindow { group: at(&groups, st.a)?, window: at(&wins, st.b)? }),
        21 => go(Action::ActivateTab { tab: at(&tabs, st.a)? }),
        22 => go(Action::SetPinnedUrl { tab: at(&pinned, st.a)?, url: Some(site(st.b)) }),
        23 => go(Action::FocusWindow { window: at(&wins, st.a)? }),
        24 => { let window = at(&wins, st.a)?; let l = ardia_state::saved_layout::SavedLayout::of(&s, &window, None)?; w.layouts[st.dev % 3].push(l); Some("SaveLayout".into()) }
        25 => { let layout = at(&w.layouts[st.dev % 3], st.a)?; go(Action::RestoreLayout { window: at(&wins, st.b)?, layout: Box::new(layout), close_others: st.c % 2 == 0 }) }
        26 => { w.on[st.dev % 3]?; m.engine.stop(false); w.on[st.dev % 3] = None; Some("SyncOff".into()) }
        27 | 28 => {
            if w.on[st.dev % 3].is_some() { return None }
            let f = st.a % 2;
            let path = pstr(w.folders[f].path());
            match (0..3).find(|i| w.on[*i] == Some(f)) {
                Some(i) => { w.m[i].cycles(1); let words = w.m[i].words(); m.engine.enter_phrase(&path, &words).ok()?; }
                None => { if std::fs::read_dir(w.folders[f].path()).unwrap().next().is_some() { w.folders[f] = tmp(); } m.engine.turn_on(&pstr(w.folders[f].path())).ok()?; }
            }
            m.cycles(2);
            w.on[st.dev % 3] = Some(f);
            Some("SyncOn".into())
        }
        29 => { w.on[st.dev % 3]?; let patch = ProfilePatch { sync_tabs: Some(true), ..ProfilePatch::default() }; m.store.dispatch(Action::UpdateProfile { profile: p(), patch }).ok()?; m.engine.set_open_tabs_synced(&p(), true); Some("OpenTabSyncOn".into()) }
        30 => { let other = s.profiles.values().find(|x| x.id != p() && !x.id.is_incognito()).map(|x| x.id.clone()).unwrap_or_else(|| super::rebase_tests::create_profile(&m.store, "Other")); go(Action::MoveTabsToProfile { tabs: vec![at(&tabs, st.a)?], profile: other, before: None, background: true }) }
        31 => { let mut v: Vec<_> = s.tabs.values().filter(|t| t.profile_id != p()).map(|t| t.id.clone()).collect(); v.sort(); go(Action::MoveTabsToProfile { tabs: vec![at(&v, st.a)?], profile: p(), before: None, background: true }) }
        40 => { let g = at(&groups, st.a)?; go(Action::UpdateGroup { group: g, patch: GroupPatch { name: Some(format!("G{}", st.b % 3)), ..GroupPatch::default() } }) }
        41 => { let tab = at(&pinned, st.a)?; m.store.dispatch(Action::ActivateTab { tab: tab.clone() }).ok()?; let _ = m.store.dispatch(Action::UpdatePage { tab: tab.clone(), update: PageUpdate { url: Some(site(st.b)), ..PageUpdate::default() } }); go(Action::SetPinnedUrl { tab, url: Some(site(st.b)) }).map(|_| "RenamePin".into()) }
        _ => { sync(w); Some("Sync".into()) }
    }
}
type Seen = Vec<(String, usize)>;
fn walk(steps: &[Step], share: bool) -> Seen {
    let m: Vec<Mac> = ["pc-a", "pc-b", "pc-c"].iter().map(|n| mac(n)).collect();
    for x in &m {
        wire(x);
        open_win(&x.store, &p(), Some("https://filler.example/"));
        if share { x.store.dispatch(Action::UpdateSettings { patch: ardia_state::settings::SettingsPatch::new().set("shareTabsAcrossWindows", true), from_sync: false }).unwrap(); }
    }
    let mut w = World3 { m, folders: vec![tmp(), tmp()], on: vec![None; 3], layouts: vec![Vec::new(); 3], _d: vec![] };
    let mut had: Vec<_> = w.m.iter().map(|x| key_faults(&x.store.snapshot())).collect();
    let mut out = Vec::new();
    for (i, st) in steps.iter().enumerate() {
        let Some(name) = act(&mut w, st) else { continue };
        for d in 0..3 {
            let now = key_faults(&w.m[d].store.snapshot());
            for (why, _) in now.difference(&had[d]) { out.push((format!("{why} <- {name}"), i)); }
            had[d] = now;
        }
    }
    out
}
fn quiet<R>(f: impl FnOnce() -> R) -> Option<R> { std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).ok() }
fn shorter(mut steps: Vec<Step>, share: bool, what: &str, until: std::time::Instant) -> Vec<Step> {
    let has = |s: &[Step]| quiet(|| walk(s, share)).is_some_and(|f| f.iter().any(|x| x.0 == what));
    loop {
        let before = steps.len();
        let mut i = steps.len();
        while i > 0 {
            i -= 1;
            if std::time::Instant::now() > until { return steps }
            let mut less = steps.clone();
            less.remove(i);
            if has(&less) { steps = less; }
        }
        if steps.len() == before { return steps }
    }
}
#[test]
fn kp_sync() {
    std::panic::set_hook(Box::new(|_| {}));
    let n: u64 = std::env::var("KP_N").ok().and_then(|v| v.parse().ok()).unwrap_or(4000);
    let start = std::time::Instant::now();
    let runs: Vec<_> = (1..=n).into_par_iter().filter(|_| start.elapsed().as_secs() < 70).map(|seed| {
        let mut r = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
        for _ in 0..6 { r.n(2); }
        let share = r.n(4) == 0;
        let steps: Vec<Step> = (0..8 + r.n(32)).map(|_| Step { op: r.n(OPS), dev: r.n(3), a: r.n(64), b: r.n(64), c: r.n(64) }).collect();
        (steps.clone(), share, quiet(|| walk(&steps, share)))
    }).collect();
    let mut total: BTreeMap<String, (usize, Vec<Step>, bool)> = BTreeMap::new();
    for (steps, share, seen) in &runs {
        let kinds: BTreeMap<String, usize> = match seen { Some(v) => v.iter().rev().cloned().collect(), None => [("PANIC".to_owned(), steps.len() - 1)].into() };
        for (k, i) in kinds {
            let e = total.entry(k).or_insert((0, steps.clone(), *share));
            e.0 += 1;
            if i + 1 < e.1.len() { e.1 = steps[..=i].to_vec(); e.2 = *share; }
        }
    }
    println!("KP sync ran {} in {:?}", runs.len(), start.elapsed());
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let lines: Vec<String> = total.into_par_iter().map(|(k, (c, steps, share))| {
        let s = if k == "PANIC" { steps } else { shorter(steps, share, &k, until) };
        format!("KP sync {c:6} {k}\nKP   seq share={share} {k} := {s:?}")
    }).collect();
    for l in lines { println!("{l}"); }
}

const WEIGHTED: &[usize] = &[1, 2, 3, 4, 5, 4, 6, 7, 8, 9, 11, 12, 13, 14, 15, 16, 17, 18, 20, 21, 21, 24, 25, 26, 26, 26, 27, 27, 28, 28, 28, 29, 29, 30, 31, 32, 32, 32, 32, 32, 32, 40, 40, 41, 41, 41];
fn homes(s: &BrowserState) -> BTreeMap<String, BTreeSet<String>> {
    let mem = members(s);
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for t in s.tabs.values().filter(|t| t.profile_id == p() && (t.pin.is_some() || mem.contains(&t.id))) { out.entry(t.pin_key().to_owned()).or_default().insert(t.pin_home().to_owned()); }
    out
}
fn walk2(steps: &[Step], flags: usize) -> Seen {
    let m: Vec<Mac> = ["pc-a", "pc-b", "pc-c"].iter().map(|n| mac(n)).collect();
    for (i, x) in m.iter().enumerate() { wire(x); if i < 2 || flags & 1 == 0 { set_up(x, flags & 2 == 0); } else { open_win(&x.store, &p(), Some("https://filler.example/")); } }
    let mut w = World3 { m, folders: vec![tmp(), tmp()], on: vec![None; 3], layouts: vec![Vec::new(); 3], _d: vec![] };
    let mut had: Vec<_> = w.m.iter().map(|x| key_faults(&x.store.snapshot())).collect();
    let mut out = Vec::new();
    let mut look = |w: &World3, name: &str, i: usize, out: &mut Seen| for d in 0..3 {
        let now = key_faults(&w.m[d].store.snapshot());
        for (why, _) in now.difference(&had[d]) { out.push((format!("{why} <- {name}"), i)); }
        had[d] = now;
    };
    let norm = std::env::var("KP_NORM").is_ok();
    let loud = std::env::var("KP_LOUD").is_ok();
    for (i, st) in steps.iter().enumerate() {
        let Some(name) = act(&mut w, st) else { continue };
        look(&w, &name, i, &mut out);
        if loud { println!("KP   {i} {name} on {} {}", st.dev, w.m.iter().map(|m| { let s = m.store.snapshot(); let mem = members(&s); let mut v: Vec<String> = s.tabs.values().map(|t| format!("{}{}{}@{} {} k{}", if t.pin.is_some() { "PIN " } else if mem.contains(&t.id) { "member " } else { "" }, if t.page.has_page() { "loaded " } else { "" }, t.id, t.window_id, if t.profile_id == p() { "" } else { "OTHER" }, t.pin_key())).collect(); v.sort(); format!("[{}]", v.join("; ")) }).collect::<Vec<_>>().join(" ")); }
        if norm { for m in &w.m { for _ in 0..2 { let Some(window) = m.store.snapshot().windows.keys().next().cloned() else { continue }; let _ = m.store.dispatch(Action::ToggleSidebar { window }); } }
            let mut quiet = Seen::new(); look(&w, "norm", i, &mut quiet); out.extend(quiet); }
    }
    let last = steps.len().saturating_sub(1);
    for f in 0..2 {
        let on: Vec<usize> = (0..3).filter(|i| w.on[*i] == Some(f)).collect();
        if on.len() < 2 { continue }
        for _ in 0..6 { for i in &on { w.m[*i].cycles(1); } }
        let mut all: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for i in &on { for (k, v) in homes(&w.m[*i].store.snapshot()) { all.entry(k).or_default().extend(v); } }
        if all.values().any(|v| v.len() > 1) { out.push(("one key, two pins, on two computers at rest <- end".into(), last)); }
    }
    look(&w, "Sync", last, &mut out);
    out
}
#[test]
fn kp_sync2() {
    std::panic::set_hook(Box::new(|_| {}));
    let n: u64 = std::env::var("KP_N").ok().and_then(|v| v.parse().ok()).unwrap_or(60_000);
    let start = std::time::Instant::now();
    let runs: Vec<_> = (1..=n).into_par_iter().filter(|_| start.elapsed().as_secs() < 150).map(|seed| {
        let mut r = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
        for _ in 0..6 { r.n(2); }
        let flags = r.n(4);
        let steps: Vec<Step> = (0..10 + r.n(40)).map(|_| Step { op: WEIGHTED[r.n(WEIGHTED.len())], dev: r.n(3), a: r.n(64), b: r.n(64), c: r.n(64) }).collect();
        (seed, steps.clone(), flags, quiet(|| walk2(&steps, flags)))
    }).collect();
    let mut total: BTreeMap<String, (Vec<u64>, Vec<Step>, usize)> = BTreeMap::new();
    for (seed, steps, flags, seen) in &runs {
        let kinds: BTreeMap<String, usize> = match seen { Some(v) => v.iter().rev().cloned().collect(), None => [("PANIC".to_owned(), steps.len() - 1)].into() };
        for (k, i) in kinds { let e = total.entry(k).or_insert((vec![], steps.clone(), *flags)); e.0.push(*seed); if i + 1 < e.1.len() { e.1 = steps[..=i].to_vec(); e.2 = *flags; } }
    }
    println!("KP sync2 ran {} in {:?}", runs.len(), start.elapsed());
    let until = std::time::Instant::now() + std::time::Duration::from_secs(100);
    let lines: Vec<String> = total.into_par_iter().map(|(k, (seeds, mut steps, flags))| {
        let has = |s: &[Step]| quiet(|| walk2(s, flags)).is_some_and(|f| f.iter().any(|x| x.0 == k));
        if k != "PANIC" { loop { let before = steps.len(); let mut i = before; while i > 0 { i -= 1; if std::time::Instant::now() > until { break } let mut less = steps.clone(); less.remove(i); if has(&less) { steps = less; } } if steps.len() == before || std::time::Instant::now() > until { break } } }
        format!("KP sync2 {:6} {k}\nKP   seq flags={flags} {k} := {steps:?}\nKP   seeds {k} := {:?}", seeds.len(), seeds.iter().take(40).collect::<Vec<_>>())
    }).collect();
    for l in lines { println!("{l}"); }
}
fn drawn(seed: u64) -> (Vec<Step>, usize) {
    let mut r = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
    for _ in 0..6 { r.n(2); }
    let flags = r.n(4);
    ((0..10 + r.n(40)).map(|_| Step { op: WEIGHTED[r.n(WEIGHTED.len())], dev: r.n(3), a: r.n(64), b: r.n(64), c: r.n(64) }).collect(), flags)
}
#[test]
fn kp_pair() {
    std::panic::set_hook(Box::new(|_| {}));
    let start = std::time::Instant::now();
    let part: u64 = std::env::var("KP_PART").unwrap().parse().unwrap();
    let mut lines: Vec<String> = (part * 12_000 + 1..=(part + 1) * 12_000).into_par_iter().flat_map_iter(|seed| {
        let (steps, flags) = drawn(seed);
        let seen = quiet(|| walk2(&steps, flags)).unwrap_or(vec![("PANIC".into(), 0)]);
        seen.into_iter().map(move |(k, i)| format!("KP P {seed} {i} {k}")).collect::<Vec<_>>()
    }).collect();
    lines.sort();
    let s = |v: &[(usize, usize, usize, usize, usize)]| v.iter().map(|x| Step { op: x.0, dev: x.1, a: x.2, b: x.3, c: x.4 }).collect::<Vec<_>>();
    let layout = s(&[(5, 2, 60, 26, 40), (6, 2, 31, 32, 28), (24, 2, 13, 49, 46), (16, 2, 29, 35, 15), (41, 2, 18, 33, 13), (25, 2, 4, 51, 22)]);
    lines.push(format!("KP LAYOUT {:?}", walk2(&layout, 2)));
    lines.push(format!("KP DONE in {:?}", start.elapsed()));
    std::fs::create_dir_all("/tmp/kp").unwrap();
    std::fs::write("/tmp/kp/out.txt", lines.join("\n")).unwrap();
}
fn walk3(steps: &[Step], flags: usize) -> Seen {
    let Fleet { m, _d: [first, second] } = fleet_of(flags & 1 == 0, flags & 2 == 0, flags & 4 == 0, flags & 24 == 0);
    if flags & 32 == 0 { for x in &m { let patch = ProfilePatch { sync_tabs: Some(true), ..ProfilePatch::default() }; x.store.dispatch(Action::UpdateProfile { profile: p(), patch }).unwrap(); x.engine.set_open_tabs_synced(&p(), true); } }
    let mut w = World3 { m: m.into(), folders: vec![first, second], on: vec![Some(1); 3], layouts: vec![Vec::new(); 3], _d: vec![] };
    let mut had: Vec<_> = w.m.iter().map(|x| key_faults(&x.store.snapshot())).collect();
    let mut out = Vec::new();
    let mut look = |w: &World3, name: &str, i: usize, out: &mut Seen| for d in 0..3 {
        let now = key_faults(&w.m[d].store.snapshot());
        for (why, _) in now.difference(&had[d]) { out.push((format!("{why} <- {name}"), i)); }
        had[d] = now;
    };
    let norm = std::env::var("KP_NORM").is_ok();
    let loud = std::env::var("KP_LOUD").is_ok();
    for (i, st) in steps.iter().enumerate() {
        let Some(name) = act(&mut w, st) else { continue };
        look(&w, &name, i, &mut out);
        if loud { println!("KP   {i} {name} on {} {}", st.dev, w.m.iter().map(|m| { let s = m.store.snapshot(); let mem = members(&s); let mut v: Vec<String> = s.tabs.values().map(|t| format!("{}{}{}@{} {} k{}", if t.pin.is_some() { "PIN " } else if mem.contains(&t.id) { "member " } else { "" }, if t.page.has_page() { "loaded " } else { "" }, t.id, t.window_id, if t.profile_id == p() { "" } else { "OTHER" }, t.pin_key())).collect(); v.sort(); format!("[{}]", v.join("; ")) }).collect::<Vec<_>>().join(" ")); }
        if norm { for m in &w.m { for _ in 0..2 { let Some(window) = m.store.snapshot().windows.keys().next().cloned() else { continue }; let _ = m.store.dispatch(Action::ToggleSidebar { window }); } }
            let mut quiet = Seen::new(); look(&w, "norm", i, &mut quiet); out.extend(quiet); }
    }
    let last = steps.len().saturating_sub(1);
    for f in 0..2 {
        let on: Vec<usize> = (0..3).filter(|i| w.on[*i] == Some(f)).collect();
        if on.len() < 2 { continue }
        for _ in 0..6 { for i in &on { w.m[*i].cycles(1); } }
        let mut all: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for i in &on { for (k, v) in homes(&w.m[*i].store.snapshot()) { all.entry(k).or_default().extend(v); } }
        if all.values().any(|v| v.len() > 1) { out.push(("one key, two pins, on two computers at rest <- end".into(), last)); }
    }
    look(&w, "Sync", last, &mut out);
    out
}

const SWAPPED: &[usize] = &[1, 2, 3, 4, 4, 5, 5, 5, 6, 8, 8, 9, 11, 11, 12, 13, 14, 15, 16, 17, 18, 21, 21, 23, 26, 28, 29, 32, 32, 32, 32, 32, 32, 41];
#[test]
fn kp_swapped() {
    std::panic::set_hook(Box::new(|_| {}));
    let start = std::time::Instant::now();
    let part: u64 = std::env::var("KP_PART").unwrap().parse().unwrap();
    let mut lines: Vec<String> = (part * 4_000 + 1..=(part + 1) * 4_000).into_par_iter().flat_map_iter(|seed| {
        let mut r = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
        for _ in 0..6 { r.n(2); }
        let flags = r.n(64);
        let steps: Vec<Step> = (0..3 + r.n(14)).map(|_| Step { op: SWAPPED[r.n(SWAPPED.len())], dev: r.n(3), a: r.n(64), b: r.n(64), c: r.n(64) }).collect();
        let seen = quiet(|| walk3(&steps, flags)).unwrap_or(vec![("PANIC".into(), 0)]);
        seen.into_iter().map(move |(k, i)| format!("KP P {seed} {i} {k}")).collect::<Vec<_>>()
    }).collect();
    lines.sort();
    lines.push(format!("KP DONE in {:?}", start.elapsed()));
    std::fs::create_dir_all("/tmp/kp").unwrap();
    std::fs::write("/tmp/kp/out.txt", lines.join("\n")).unwrap();
}

#[test]
fn kp_shrink() {
    std::panic::set_hook(Box::new(|_| {}));
    for (seed, kind) in [(1803u64, "tab: a pin and an open one, one window <- MoveTabsToProfile"), (5715, "tab: two open in one window <- MoveTabsToProfile"), (18643, "folder: a pin and an open one, one window <- Sync")] {
        let (mut steps, flags) = drawn(seed);
        let has = |s: &[Step]| quiet(|| walk2(s, flags)).is_some_and(|f| { let first = f.iter().find(|x| x.0.contains("open in two windows")).map_or(999, |x| x.1); f.iter().any(|x| x.0 == kind && x.1 < first) });
        println!("KP shrink {seed} {kind} found {}", has(&steps));
        loop { let before = steps.len(); let mut i = before; while i > 0 { i -= 1; let mut less = steps.clone(); less.remove(i); if has(&less) { steps = less; } } if steps.len() == before { break } }
        println!("KP shrunk {seed} flags {flags} {steps:?}");
        unsafe { std::env::set_var("KP_LOUD", "1"); }
        let _ = walk2(&steps, flags);
        unsafe { std::env::remove_var("KP_LOUD"); }
    }
}
