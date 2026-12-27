
fn probe_ops() -> Vec<Op> { vec![Op::OpenWindow(0, false), Op::Peek(91), Op::PromotePeek(181), Op::NewTab(35, false, None, false), Op::ForgetTabs(vec![17]), Op::CreateProfile, Op::DropTabsInProfile(vec![8], 104, None, Lane::Row), Op::Duplicate(105), Op::NewTab(138, false, None, false), Op::GroupTabs(vec![134, 31], false), Op::DuplicateGroup(55), Op::RestoreLayout(128, 29, false), Op::Pin(225, 2), Op::DropIntoSplit(213, 15, 0), Op::Move(42, 11, 0), Op::MoveGroupToProfile(103, 49, false), Op::Navigate(175), Op::DropIntoSplit(215, 58, 0), Op::TearOff(vec![22]), Op::UntidyTabs(1, 0, false), Op::DeleteProfile(1), Op::NewTab(24, false, None, false), Op::Unsplit(115), Op::OpenWindow(0, false), Op::OpenWindow(0, false), Op::CloseElsewhere(vec![14, 124], true)] }
fn fails(ops: &[Op]) -> Option<String> {
    let old = std::panic::take_hook(); std::panic::set_hook(Box::new(|_| {}));
    let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| keeps_the_state_consistent(ops)));
    std::panic::set_hook(old);
    match got { Ok(Err(e)) => { let e = e.to_string(); (e.contains("CloseSyncedTabs") && e.contains("lost [")).then_some(e) } _ => None }
}
fn shorten(mut ops: Vec<Op>) -> Vec<Op> {
    loop {
        let n = ops.len();
        for size in (1..=4usize).rev() { let mut at = 0; while at + size <= ops.len() { let mut t = ops.clone(); t.drain(at..at + size); if fails(&t).is_some() { ops = t; } else { at += 1; } } }
        for a in 0..ops.len() { for b in a + 1..ops.len() { if b < ops.len() { let mut t = ops.clone(); t.remove(b); t.remove(a); if fails(&t).is_some() { ops = t; } } } }
        if ops.len() == n { return ops; }
    }
}
fn cut(s: String, n: usize) -> String { s.chars().take(n).collect() }
fn trace(tag: &str, ops: &[Op]) {
    let mut w = World::new(); w.open();
    println!("PROBE {tag} {} steps: {ops:?}", ops.len());
    println!("PROBE {tag} why: {}", fails(ops).unwrap_or_else(|| "does not fail".into()));
    let show = |t: &Tab| format!("{} win={} prof={} url={:?} home={:?} pin={:?} key={} page={:?} active={} peek={}", t.id, t.window_id, t.profile_id, t.url, t.pinned_url, t.pin, t.pin_key(), t.page.kind, t.last_active_at, t.live.peek);
    for (n, op) in ops.iter().enumerate() {
        let Some(a) = action(&w.state, op) else { println!("PROBE {tag} {n} {op:?} skipped"); continue };
        let before = w.state.clone(); let said = cut(format!("{a:?}"), 330); let ok = w.try_act(a).is_ok();
        println!("PROBE {tag} {n} {op:?} ok={ok} -> {said}");
        for t in before.tabs.values().filter(|t| !w.state.tabs.contains_key(t.id.as_str())) { println!("PROBE {tag}   - {}", show(t)); }
        for t in w.state.tabs.values() { match before.tabs.get(t.id.as_str()) { None => println!("PROBE {tag}   + {}", show(t)), Some(b) if show(b) != show(t) => println!("PROBE {tag}   ~ {}", show(t)), _ => {} } }
        for g in w.state.groups.values().filter(|g| !before.groups.contains_key(&g.id)) { println!("PROBE {tag}   g {}", cut(format!("{g:?}"), 260)); }
        for c in w.state.closed.tabs.iter().filter(|c| !before.closed.tabs.iter().any(|b| b.id == c.id)) { println!("PROBE {tag}   closed list: tab={:?} url={:?} key={:?}", c.tab_id, c.tab.url, c.tab.id_or_none()); }
    }
}
trait IdOrNone { fn id_or_none(&self) -> &'static str { "" } }
impl<T> IdOrNone for T {}


fn layout(tag: &str, s: &BrowserState) {
    for w in s.windows.values() { println!("PROBE {tag}   win {} prof={} tabs={:?} active={:?}", w.id, w.profile_id, w.tab_ids.iter().map(|t| t.to_string()).collect::<Vec<_>>(), w.active_tab_ids.values().map(|t| t.to_string()).collect::<Vec<_>>()); }
    for g in s.groups.values() { println!("PROBE {tag}   folder {} win={} parent={:?} pinned={} key={} tabs={:?}", g.id, g.window_id, g.parent_id, g.pinned, g.pin_key(), g.tab_ids.iter().map(|t| t.to_string()).collect::<Vec<_>>()); }
    for p in s.splits.values() { println!("PROBE {tag}   split {} tabs={:?}", p.id, p.tab_ids().iter().map(|t| t.to_string()).collect::<Vec<_>>()); }
}

#[test]
fn probe_trace() {
    let ops = probe_ops(); let mut w = World::new(); w.open(); let last = ops.len() - 1;
    for op in &ops[..last] { if let Some(a) = action(&w.state, op) { let _ = w.try_act(a); } }
    for other in [None, Some("https://m-only.example/page")] {
        let mut s = w.state.clone();
        if let Some(url) = other { let m = s.tabs.keys().find(|t| t.to_string() == "tab-test-m").cloned().unwrap(); let mut t = (*s.tabs[&m]).clone(); t.url = url.into(); std::sync::Arc::make_mut(&mut s.tabs).insert(m, std::sync::Arc::new(t)); }
        let at = s.clone(); let a = action(&s, &ops[last]).unwrap(); let now = w.now + 1_000;
        println!("PROBE trace m url {:?} action {a:?}", other); unsafe { std::env::set_var("TR", "1") }; let _ = s.apply(a.clone(), now, &w.ids); unsafe { std::env::remove_var("TR") };
        println!("PROBE trace lost={:?} listed={:?} same address still open in={:?}", lost_for_good(&at, &a, &s, now), s.closed.tabs.iter().skip(at.closed.tabs.len()).map(|c| format!("{:?}:{}", c.tab_id, c.tab.url)).collect::<Vec<_>>(), s.tabs.values().filter(|t| Some(&t.url) == at.tabs.values().find(|m| m.id.to_string() == "tab-test-m").map(|m| &m.url)).map(|t| t.id.to_string()).collect::<Vec<_>>());
    }
}

fn sync_lists(s: &BrowserState) -> Vec<(String, Vec<TabId>)> {
    let mut out = Vec::new();
    for profile in s.profile_order.iter() {
        if profile.is_incognito() { continue; }
        let inside = |t: &Tab| t.pin.is_some() || s.in_pinned_container(t.id.as_str());
        let mut pinned: Vec<String> = s.tabs.values().filter(|t| t.profile_id == *profile && inside(t)).map(|t| t.pin_key().to_owned()).collect();
        if let Some(park) = s.persisted.parked_pins.get(profile) { pinned.extend(park.tabs.iter().map(|p| p.id.to_string())); }
        let mut keys: Vec<(String, Vec<TabId>)> = Vec::new();
        for w in s.windows.values().filter(|w| w.kind == WindowKind::Main) { for id in &w.tab_ids {
            let Some(t) = s.tabs.get(id) else { continue };
            if t.profile_id != *profile || inside(t) || t.live.peek || t.url.is_empty() || is_new_tab_url(&t.url) || !t.url.contains("://") || pinned.iter().any(|k| k == t.pin_key()) { continue; }
            match keys.iter_mut().find(|k| k.0 == t.pin_key()) { Some(k) => k.1.push(id.clone()), None => keys.push((t.pin_key().to_owned(), vec![id.clone()])) }
        } }
        for i in 0..keys.len().min(9) { out.push((keys[i].0.clone(), keys[i].1.clone())); for j in i + 1..keys.len().min(9) { out.push((format!("{}+{}", keys[i].0, keys[j].0), keys[i].1.iter().chain(&keys[j].1).cloned().collect())); } }
        if keys.len() > 2 { out.push(("all".into(), keys.iter().flat_map(|k| k.1.clone()).collect())); }
    }
    out
}
fn real_lists(s: &BrowserState, any_list: bool) -> Vec<(String, Vec<TabId>)> {
    if std::env::var("SYNC").is_ok() && !any_list { let mut l = sync_lists(s); if std::env::var("HAND").is_ok() { l.retain(|x| x.0 != "all" && !x.0.contains('+')); } return l; }
    let mut out = Vec::new();
    let mut add = |name: String, can: Vec<TabId>, most: usize| {
        for i in 0..can.len().min(most) { out.push((name.clone(), vec![can[i].clone()])); for j in i + 1..can.len().min(most) { out.push((name.clone(), vec![can[i].clone(), can[j].clone()])); } }
        if can.len() > 2 { out.push((name, can)); }
    };
    if any_list { add("any".into(), s.tabs.keys().cloned().collect(), 14); return out; }
    for g in s.groups.values() {
        let Some(w) = s.windows.get(&g.window_id) else { continue };
        if !g.pinned || g.parent_id.is_some() || w.kind != WindowKind::Main || g.profile_id.is_incognito() { continue; }
        let shown = s.active_tab(w.id.as_str()).map(|t| t.id.clone());
        let mut inside: Vec<TabId> = g.tab_ids.clone();
        for k in s.groups.values() { let mut up = k.parent_id.clone(); while let Some(p) = up { if p == g.id { for t in &k.tab_ids { if !inside.contains(t) { inside.push(t.clone()); } } break; } up = s.groups.get(&p).and_then(|x| x.parent_id.clone()); } }
        let can: Vec<TabId> = inside.into_iter().filter(|id| s.tabs.get(id).is_some_and(|t| !t.page.has_page()) && Some(id) != shown.as_ref()).collect();
        add(g.id.to_string(), can, 6);
    }
    out
}
#[derive(Default)]
struct Seen { lists: u64, with_list: u64, stopped: u64 }
fn real_loss(ops: &[Op], any_list: bool, seen: &mut Seen) -> Option<(usize, String, bool)> {
    let mut w = World::new(); w.open(); let mut best = None; let mut had = false;
    for (n, op) in ops.iter().enumerate() {
        let Some(a) = action(&w.state, op) else { continue };
        if w.try_act(a).is_err() { seen.stopped += 1; continue; }
        if any_list && n + 2 < ops.len() { continue; }
        for (g, list) in real_lists(&w.state, any_list) {
            had = true; seen.lists += 1;
            let act = if std::env::var("ELSE").is_ok() { Action::CloseTabsClosedElsewhere { tabs: list.clone() } } else { Action::CloseSyncedTabs { tabs: list.clone() } }; let mut s = w.state.clone(); let now = w.now + 1_000;
            if s.apply(act.clone(), now, &w.ids).is_err() { continue; }
            let lost: Vec<TabId> = lost_for_good(&w.state, &act, &s, now);
            if lost.is_empty() { continue; }
            let gone = lost.iter().any(|l| !s.tabs.values().any(|t| t.url == w.state.tabs[l].url));
            let said = format!("folder {g} list={list:?} lost={:?} address gone everywhere={gone}", lost.iter().map(|l| format!("{l} {} win={} page={:?}", w.state.tabs[l].url, w.state.tabs[l].window_id, w.state.tabs[l].page.kind)).collect::<Vec<_>>());
            if best.is_none() || gone { best = Some((n, said, gone)); if gone { return best; } }
        }
    }
    if had { seen.with_list += 1; }
    best
}
fn guarded(ops: &[Op], any_list: bool, seen: &mut Seen, broke: &mut Vec<String>) -> Option<(usize, String, bool)> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| real_loss(ops, any_list, seen))) { Ok(r) => r, Err(e) => { broke.push(e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()); None } }
}
fn shorten_real(mut ops: Vec<Op>, any_list: bool, need_gone: bool) -> Vec<Op> {
    let bad = |o: &[Op]| guarded(o, any_list, &mut Seen::default(), &mut Vec::new()).is_some_and(|b| b.2 || !need_gone);
    loop { let n = ops.len(); for size in (1..=3usize).rev() { let mut at = 0; while at + size <= ops.len() { let mut t = ops.clone(); t.drain(at..at + size); if bad(&t) { ops = t; } else { at += 1; } } } if ops.len() == n { return ops; } }
}
fn other_seed(page: bool) -> Vec<Op> { vec![Op::Settings(32), Op::Pin(159, 2), Op::Navigate(26), Op::Commit(77, false), Op::OpenWindow(0, true), Op::NewTab(82, true, None, false), Op::NewTab(227, page, None, false), Op::DropIntoSplit(131, 134, 2), Op::OpenWindow(0, true), Op::DropIntoSplit(65, 212, 0), Op::Pin(66, 2), Op::Activate(215), Op::GroupTabs(vec![246, 40, 184], false), Op::OpenWindow(0, false), Op::GroupTabs(vec![120, 118], false), Op::OpenWindow(0, false), Op::DropIntoSplit(250, 137, 0)] }
#[test]
fn probe_real() {
    let any_list = std::env::var("ANY").is_ok(); let seeded = std::env::var("SEEDED").is_ok(); let tag = if any_list { "any" } else { "real" };
    std::panic::set_hook(Box::new(|_| {}));
    let mut seen = Seen::default(); let mut broke = Vec::new(); let ops = probe_ops();
    for list in [false, true] { println!("PROBE {tag} the original sequence before its last step, any list={list}: {:?}", guarded(&ops[..ops.len() - 1], list, &mut seen, &mut broke)); }
    println!("PROBE {tag} the original sequence: lists={} stopped={} panics={broke:?}", seen.lists, seen.stopped);
    for page in [false, true] { for list in [false, true] { println!("PROBE {tag} the 17 steps, page={page} any list={list}: {:?}", guarded(&other_seed(page), list, &mut seen, &mut broke)); } }
    let n = any::<u8>;
    let extra = prop_oneof![ 3 => (n(), n(), 0u8..4).prop_map(|(t, a, s)| Op::DropIntoSplit(t, a, s)), 3 => (n(), 0u8..3).prop_map(|(t, k)| Op::Pin(t, k)), 2 => proptest::collection::vec(n(), 2..4).prop_map(|t| Op::GroupTabs(t, false)), 2 => proptest::collection::vec(n(), 2..4).prop_map(|t| Op::GroupTabs(t, true)), 2 => n().prop_map(|g| Op::PinGroup(g, true)), 2 => (n(), n(), any::<bool>()).prop_map(|(g, t, p)| Op::UntidyTabs(g, t, p)), 2 => n().prop_map(Op::Navigate), 2 => (n(), any::<bool>()).prop_map(|(t, f)| Op::Commit(t, f)), 3 => n().prop_map(Op::Sleep), 2 => any::<bool>().prop_map(|i| Op::OpenWindow(0, i)), 12 => op() ];
    let mut runner = TestRunner::new(ProptestConfig::default()); let plan = proptest::collection::vec(extra, 6..60);
    let start = std::time::Instant::now(); let mut told = 0; let (mut tried, mut hits, mut gone) = (0u64, 0u32, 0u32); let mut best: Vec<(bool, Vec<Op>)> = Vec::new(); seen = Seen::default(); broke.clear();
    while start.elapsed().as_secs() < 240 {
        let mut ops = plan.new_tree(&mut runner).unwrap().current(); if seeded { ops.truncate(12); let mut o = if tried % 2 == 0 { other_seed(tried % 4 == 0) } else { let mut o = probe_ops(); o.pop(); o };  o.extend(ops); ops = o; } tried += 1;
        if let Some(b) = guarded(&ops, any_list, &mut seen, &mut broke) { hits += 1; if b.2 { gone += 1; } if best.iter().filter(|x| x.0 == b.2).count() < 3 { best.push((b.2, shorten_real(ops, any_list, b.2))); } }
        if start.elapsed().as_secs() / 60 > told { told += 1; println!("PROBE {tag} minute {told}: tried={tried} with_list={} lists={} hits={hits} gone={gone} stopped={} panics={}", seen.with_list, seen.lists, seen.stopped, broke.len()); }
    }
    println!("PROBE {tag} total: tried={tried} with_list={} lists={} hits={hits} gone={gone} stopped={} panics={}", seen.with_list, seen.lists, seen.stopped, broke.len());
    broke.sort(); broke.dedup(); for b in broke.iter().take(5) { println!("PROBE {tag} panic text: {}", cut(b.clone(), 300)); }
    best.sort_by_key(|b| (!b.0, b.1.len())); for (g, o) in &best { println!("PROBE {tag} example gone={g} {} steps {o:?} => {:?}", o.len(), guarded(o, any_list, &mut Seen::default(), &mut Vec::new())); }
    if let Some((_, o)) = best.first() { trace("realtrace", o); }
}

#[test]
fn probe_hand() {
    std::panic::set_hook(Box::new(|_| {}));
    let n = any::<u8>;
    let plan = proptest::collection::vec(prop_oneof![ 3 => Just(Op::OpenWindow(0, true)), 3 => (n(), any::<bool>()).prop_map(|(w, u)| Op::NewTab(w, u, None, false)), 3 => n().prop_map(Op::Navigate), 3 => n().prop_map(|t| Op::Commit(t, false)), 5 => (n(), 0u8..3).prop_map(|(t, k)| Op::Pin(t, k)), 5 => (n(), n(), 0u8..4).prop_map(|(t, a, s)| Op::DropIntoSplit(t, a, s)), 2 => proptest::collection::vec(n(), 1..3).prop_map(|t| Op::GroupTabs(t, true)), 1 => n().prop_map(|g| Op::PinGroup(g, true)), 1 => n().prop_map(Op::Activate), 1 => n().prop_map(Op::Sleep) ], 4..11);
    let mut runner = TestRunner::new(ProptestConfig::default()); let start = std::time::Instant::now();
    let (mut tried, mut hits, mut gone) = (0u64, 0u64, 0u64); let mut seen = Seen::default(); let mut broke = Vec::new(); let mut best: Vec<(bool, Vec<Op>)> = Vec::new();
    while start.elapsed().as_secs() < 200 {
        let ops = plan.new_tree(&mut runner).unwrap().current(); tried += 1;
        if let Some(b) = guarded(&ops, false, &mut seen, &mut broke) { hits += 1; gone += u64::from(b.2); if hits <= 150 { best.push((b.2, shorten_real(ops, false, b.2))); } }
    }
    println!("PROBE hand total: tried={tried} with_list={} lists={} hits={hits} gone={gone} stopped={} panics={}", seen.with_list, seen.lists, seen.stopped, broke.len());
    best.sort_by_key(|b| (b.1.len(), !b.0));
    for want in [true, false] { let mut shown = 0; for (g, o) in best.iter().filter(|b| b.0 == want) { if shown == 4 { break; } shown += 1; let b = guarded(o, false, &mut Seen::default(), &mut Vec::new()); println!("PROBE hand example gone={g} {} steps {o:?} => {b:?}", o.len()); } }
    for want in [true, false] { if let Some((_, o)) = best.iter().find(|b| b.0 == want) {
        trace("handtrace", o);
        let mut w = World::new(); w.open(); for op in o { if let Some(a) = action(&w.state, op) { let _ = w.try_act(a); } } layout("handtrace", &w.state);
        for (_, list) in real_lists(&w.state, false) {
            let act = if std::env::var("ELSE").is_ok() { Action::CloseTabsClosedElsewhere { tabs: list.clone() } } else { Action::CloseSyncedTabs { tabs: list.clone() } }; let mut s = w.state.clone(); let now = w.now + 1_000; let _ = s.apply(act.clone(), now, &w.ids);
            let lost = lost_for_good(&w.state, &act, &s, now); if lost.is_empty() { continue; }
            println!("PROBE handtrace close {act:?} lost={lost:?}"); let mut s = w.state.clone(); unsafe { std::env::set_var("TR", "1") }; let _ = s.apply(act, now, &w.ids); unsafe { std::env::remove_var("TR") }; layout("handtrace after", &s);
            println!("PROBE handtrace after open: {:?} closed list: {:?}", s.tabs.values().map(|t| format!("{} {} key={}", t.id, t.url, t.pin_key())).collect::<Vec<_>>(), s.closed.tabs.iter().map(|c| format!("{:?} {}", c.tab_id, c.tab.url)).collect::<Vec<_>>()); break;
        }
    } }
}
