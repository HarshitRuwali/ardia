
use std::collections::HashSet;

fn kept_addresses(s: &BrowserState, closed: bool) -> HashSet<(bool, String)> {
    let mut out = HashSet::new();
    let mut add = |url: &str, saved: Option<&str>| {
        for (is_saved, x) in [(false, Some(url)), (true, saved)] {
            if let Some(x) = x.filter(|x| x.starts_with("http")) { out.insert((is_saved, x.to_owned())); }
        }
    };
    for t in s.tabs.values() { add(&t.url, t.pinned_url.as_deref()); }
    for p in s.persisted.parked_pins.values() {
        for t in &p.tabs { add(&t.snapshot.url, t.snapshot.pinned_url.as_deref()); }
    }
    if closed { for t in s.closed.snapshots() { add(&t.url, t.pinned_url.as_deref()); } }
    out
}

fn held_splits(s: &BrowserState) -> Vec<(bool, String)> {
    let page = |t: &TabId| s.tabs.get(t).map(|t| t.url.clone()).unwrap_or_default();
    let named = |kind: &str, ids: &[TabId]| {
        let mut urls: Vec<String> = ids.iter().map(page).filter(|u| !u.is_empty()).collect();
        urls.sort();
        urls.dedup();
        (urls.len() > 0).then(|| (false, format!("{kind} {urls:?}")))
    };
    let mut out: Vec<(bool, String)> = s.splits.values().filter_map(|v| named("split", &v.tab_ids())).collect();
    out.extend(s.groups.values().filter_map(|g| named(if g.pinned { "pinned-folder" } else { "folder" }, &g.tab_ids)));
    out.extend(s.tabs.values().filter(|t| t.pin.is_some() && !t.url.is_empty()).map(|t| (false, format!("{} {} {:?}", if t.pin.as_ref().is_some_and(TabPin::is_tile) { "topapp" } else { "row" }, t.url, t.pinned_url))));
    out
}

fn gone(ops: &[Op], moves: &mut usize) -> Vec<(usize, String, String)> {
    let mut out = Vec::new();
    let mut w = if std::env::var("WIDE").is_ok() && ops.len() % 2 == 0 { crate::profile_moves::sharing_spaces().0 } else { let mut w = World::new(); w.open(); w };
    for (i, op) in ops.iter().enumerate() {
        let Some(mut a) = action(&w.state, op) else { continue };
        let fresh = format!("https://n{i}.test/");
        match &mut a {
            Action::Navigate { input, .. } => *input = fresh,
            Action::NewTab { tab, .. } if tab.url.is_some() => tab.url = Some(fresh),
            Action::UpdatePage { update, .. } if update.url.is_some() => update.url = Some(fresh),
            Action::SetPinnedUrl { url, .. } if url.is_some() => *url = Some(fresh),
            _ => {}
        }
        let shown = format!("{a:?}");
        let name = shown.split([' ', '{', '(']).next().unwrap().to_owned();
        let moving = ["MoveGroupToProfile", "MoveTabsToProfile", "DropTabsInProfile"].contains(&name.as_str());
        if moving {
            let mut was = kept_addresses(&w.state, false);
            was.extend(held_splits(&w.state));
            let lost = |off: bool, extra: bool, w: &World| -> Option<HashSet<(bool, String)>> {
                let mut c = World::from_state(w.state.clone());
                c.now = w.now;
                if extra {
                    let mut add = Vec::new();
                    for (id, win) in c.state.windows.iter().filter(|(_, w)| w.kind == WindowKind::Main) {
                        let profiles: HashSet<ProfileId> = win.tab_ids.iter().map(|t| c.state.tabs[t].profile_id.clone()).filter(|p| !p.is_incognito()).collect();
                        for p in profiles { add.push((id.clone(), p)); }
                    }
                    for (n, (win, p)) in add.into_iter().enumerate() {
                        let id = TabId::new(format!("extra-{n}"));
                        let tab = ardia_state::tabs::Tab::new(id.clone(), win.clone(), p, "", 0);
                        std::sync::Arc::make_mut(&mut c.state.tabs).insert(id.clone(), std::sync::Arc::new(tab));
                        let all = std::sync::Arc::make_mut(&mut c.state.windows);
                        std::sync::Arc::make_mut(all.get_mut(&win).unwrap()).tab_ids.push(id);
                    }
                }
                c.ids = ardia_state::ids::IdGen::with_launch("pair");
                let a = a.clone();
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    ardia_state::FIX_OFF.with(|x| x.set(off));
                    let ok = c.try_act(a).is_ok();
                    ardia_state::FIX_OFF.with(|x| x.set(false));
                    ok.then(|| { let mut k = kept_addresses(&c.state, true); k.extend(held_splits(&c.state)); k })
                }));
                ardia_state::FIX_OFF.with(|x| x.set(false));
                let after = r.ok()??;
                let anywhere: HashSet<&str> = after.iter().map(|x| x.1.as_str()).collect();
                Some(was.iter().filter(|(_, u)| !anywhere.contains(u.as_str())).cloned().collect())
            };
            if let (Some(on), Some(off)) = (lost(false, false, &w), lost(true, false, &w)) {
                *moves += 1;
                let what = |saved: bool, u: &str| if !u.starts_with("http") { u.split(' ').next().unwrap().to_owned() } else if saved { "saved address".to_owned() } else { "page".to_owned() };
                let more: Vec<_> = on.difference(&off).cloned().collect();
                if !more.is_empty() {
                    let control = lost(true, true, &w);
                    for (s, u) in more {
                        let same = match &control { Some(c) if c.contains(&(s, u.clone())) => "same-on-main-with-another-tab", Some(_) => "NEW", None => "control-failed" };
                        out.push((i, format!("ONLY-BRANCH {name}: {} {same}", what(s, &u)), u));
                    }
                }
                for (s, u) in off.difference(&on) { out.push((i, format!("ONLY-MAIN {name}: {}", what(*s, u)), u.clone())); }
                for (s, u) in on.intersection(&off) { out.push((i, format!("BOTH {name}: {}", what(*s, u)), u.clone())); }
            }
        }
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| w.try_act(a).is_ok())).is_err() { break }
    }
    out
}

#[test]
fn probe_gone() {
    std::panic::set_hook(Box::new(|_| {}));
    let base: u64 = std::env::var("SURVEY").unwrap().parse().unwrap();
    let found = std::sync::Mutex::new(BTreeMap::<String, (usize, usize, Vec<Op>)>::new());
    let moves = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for t in 0..4u64 {
            let (found, moves) = (&found, &moves);
            scope.spawn(move || {
                let mut seed = [0u8; 32];
                seed[..8].copy_from_slice(&(base * 10 + t + 1).to_le_bytes());
                let rng = proptest::test_runner::TestRng::from_seed(proptest::test_runner::RngAlgorithm::ChaCha, &seed);
                let mut runner = TestRunner::new_with_rng(ProptestConfig::default(), rng);
                let plan = proptest::collection::vec(focused(), 5..45);
                let mut m = 0;
                for _ in 0..60_000 {
                    let ops = plan.new_tree(&mut runner).unwrap().current();
                    let lost = gone(&ops, &mut m);
                    if lost.is_empty() { continue; }
                    let mut f = found.lock().unwrap();
                    let mut seen = HashSet::new();
                    for (i, what, _) in lost {
                        let cut = ops[..=i].to_vec();
                        let e = f.entry(what.clone()).or_insert((0, 0, cut.clone()));
                        e.0 += 1;
                        e.1 += usize::from(seen.insert(what));
                        if cut.len() < e.2.len() { e.2 = cut; }
                    }
                }
                moves.fetch_add(m, std::sync::atomic::Ordering::Relaxed);
            });
        }
    });
    println!("GONE sequences 240000 moves {}", moves.into_inner());
    for (what, (n, seqs, mut ops)) in found.into_inner().unwrap() {
        while let Some(l) = (0..ops.len()).find_map(|k| { let mut l = ops.clone(); l.remove(k); gone(&l, &mut 0).iter().any(|x| x.1 == what).then_some(l) }) { ops = l; }
        println!("GONE {n:6} in {seqs:6} sequences  {what} || {ops:?}");
    }
}
