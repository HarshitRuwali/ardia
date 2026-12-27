
fn probe_ops() -> Vec<Op> { vec![Op::OpenWindow(0, false), Op::Peek(91), Op::PromotePeek(181), Op::NewTab(35, false, None, false), Op::ForgetTabs(vec![17]), Op::DropPinnedRows(vec![3], Some(0)), Op::CreateProfile, Op::Reopen(None), Op::Commit(15, false), Op::DropTabsInProfile(vec![8], 104, None, Lane::Row), Op::Duplicate(105), Op::NewTab(138, false, None, false), Op::GroupTabs(vec![134, 31], false), Op::DuplicateGroup(55), Op::RestoreLayout(128, 29, false), Op::Pin(225, 2), Op::DropIntoSplit(213, 15, 0), Op::Move(42, 11, 0), Op::MoveGroupToProfile(103, 49, false), Op::Navigate(175), Op::DropIntoSplit(215, 58, 0), Op::TearOff(vec![22]), Op::UntidyTabs(1, 0, false), Op::DeleteProfile(1), Op::NewTab(24, false, None, false), Op::Unsplit(115), Op::OpenWindow(0, false), Op::OpenWindow(0, false), Op::CloseElsewhere(vec![14, 124], false)] }
fn fails(ops: &[Op]) -> Option<String> {
    let old = std::panic::take_hook(); std::panic::set_hook(Box::new(|_| {}));
    let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| keeps_the_state_consistent(ops)));
    std::panic::set_hook(old);
    match got { Ok(Err(e)) => { let e = e.to_string(); (e.contains("CloseTabsClosedElsewhere") && e.contains("lost [")).then_some(e) } _ => None }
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

#[test]
fn probe_original() { let o = probe_ops(); trace("original", &o); let s = shorten(o); trace("shortened", &s); }

fn small() -> impl Strategy<Value = Op> {
    let n = any::<u8>;
    let some = || proptest::collection::vec(any::<u8>(), 1..3);
    prop_oneof![
        3 => (n(), any::<bool>()).prop_map(|(w, i)| Op::OpenWindow(w, i)),
        3 => (n(), any::<bool>(), any::<bool>()).prop_map(|(w, a, b)| Op::NewTab(w, a, None, b)),
        3 => n().prop_map(Op::Navigate), 3 => (n(), any::<bool>()).prop_map(|(t, f)| Op::Commit(t, f)),
        3 => (n(), n()).prop_map(|(t, k)| Op::Pin(t, k)), 2 => n().prop_map(Op::Activate), 1 => n().prop_map(Op::Sleep),
        2 => some().prop_map(Op::Group), 2 => (n(), any::<bool>()).prop_map(|(g, p)| Op::PinGroup(g, p)), 1 => (n(), n()).prop_map(|(a, b)| Op::SplitPane(a, b)),
        1 => (n(), n()).prop_map(|(a, b)| Op::SplitBeside(a, b)), 1 => Just(Op::CreateProfile), 1 => n().prop_map(Op::DeleteProfile), 1 => n().prop_map(Op::Duplicate),
        5 => some().prop_map(|t| Op::CloseElsewhere(t, false)),
    ]
}

#[test]
fn probe_search() {
    let mut runner = TestRunner::new(ProptestConfig::default()); let plan = proptest::collection::vec(small(), 2..12);
    let end = std::time::Instant::now() + std::time::Duration::from_secs(420); let (mut tried, mut hit) = (0u64, 0u32); let mut best: Vec<Vec<Op>> = Vec::new();
    while std::time::Instant::now() < end {
        let ops = plan.new_tree(&mut runner).unwrap().current(); tried += 1;
        if fails(&ops).is_some() { hit += 1; if hit <= 400 { let s = shorten(ops); if best.iter().all(|b| format!("{b:?}") != format!("{s:?}")) { best.push(s); best.sort_by_key(|b| (b.len(), format!("{b:?}").len())); best.truncate(6); } } }
    }
    println!("PROBE search {tried} sequences, {hit} lost a tab"); for (i, b) in best.iter().enumerate() { trace(&format!("short{i}"), b); }
}
