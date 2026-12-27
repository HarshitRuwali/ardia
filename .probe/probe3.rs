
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
fn probe_variants() {
    let ops = probe_ops(); let mut w = World::new(); w.open();
    let last = ops.len() - 1;
    for (n, op) in ops[..last].iter().enumerate() { if let Some(a) = action(&w.state, op) { let _ = w.try_act(a); } if n >= 12 { println!("PROBE layout after step {n} {op:?}"); layout("layout", &w.state); } }
    let at = w.state.clone();
    let id = |s: &str| at.tabs.keys().find(|t| t.to_string() == s).cloned();
    let ids: Vec<TabId> = at.tabs.keys().cloned().collect();
    let mut lists: Vec<(String, Vec<TabId>)> = vec![("18+c".into(), ["tab-test-18", "tab-test-c"].iter().filter_map(|t| id(t)).collect())];
    for t in &ids { lists.push((t.to_string(), vec![t.clone()])); }
    for (name, tabs) in &lists {
        for kind in ["synced", "elsewhere"] {
            let a = if kind == "synced" { Action::CloseSyncedTabs { tabs: tabs.clone() } } else { Action::CloseTabsClosedElsewhere { tabs: tabs.clone() } };
            let mut s = at.clone(); let now = w.now + 1_000; let r = s.apply(a.clone(), now, &w.ids).is_ok();
            let gone: Vec<String> = at.tabs.values().filter(|t| !s.tabs.contains_key(t.id.as_str())).map(|t| format!("{}:{}:{:?}", t.id, t.url, t.page.kind)).collect();
            println!("PROBE variant {kind} {name} ok={r} lost={:?} gone={gone:?} listed={:?}", lost_for_good(&at, &a, &s, now).iter().map(|t| t.to_string()).collect::<Vec<_>>(), s.closed.tabs.iter().skip(at.closed.tabs.len()).map(|c| format!("{:?}:{}", c.tab_id, c.tab.url)).collect::<Vec<_>>());
            if kind == "synced" && name == "18+c" { layout("after", &s); }
        }
    }
}
