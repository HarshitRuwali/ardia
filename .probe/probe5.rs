
fn seven() -> Vec<Op> { vec![Op::Navigate(223), Op::OpenWindow(0, true), Op::Pin(176, 2), Op::Commit(9, false), Op::DropIntoSplit(8, 220, 1), Op::DropIntoSplit(14, 113, 3), Op::Pin(255, 1)] }
#[test]
fn probe_hand() {
    for (name, ops, target) in [("rows", seven(), "tab-test-4"), ("folder", vec![Op::OpenWindow(0, true), Op::GroupTabs(vec![107], true), Op::Commit(160, false), Op::Commit(126, false), Op::DropIntoSplit(144, 24, 0), Op::Pin(241, 1), Op::DropIntoSplit(122, 180, 0)], "tab-test-2")] {
        let mut w = World::new(); w.open();
        for op in &ops { let a = action(&w.state, op); println!("PROBE hand {name} {op:?} -> {}", a.as_ref().map(|a| format!("{a:?}").chars().take(200).collect::<String>()).unwrap_or_default()); if let Some(a) = a { let _ = w.try_act(a); } }
        let Some(x) = w.state.tabs.keys().find(|t| t.to_string() == target).cloned() else { println!("PROBE hand {name} no {target}"); continue };
        let at = u8::try_from(w.state.tabs.keys().position(|t| *t == x).unwrap()).unwrap();
        let show = |s: &BrowserState| s.tabs.values().map(|t| format!("{} {} win={} pin={:?} key={}", t.id, t.url, t.window_id, t.pin, t.pin_key())).collect::<Vec<_>>();
        println!("PROBE hand {name} before: {:?}", show(&w.state));
        let acts = [("closed on another device", Some(Action::CloseTabsClosedElsewhere { tabs: vec![x.clone()] })), ("CloseSyncedTabs", Some(Action::CloseSyncedTabs { tabs: vec![x.clone()] })), ("closed by hand", action(&w.state, &Op::Close(vec![at], false))), ("closed by hand, last", action(&w.state, &Op::Close(vec![at], true))), ("split ended", action(&w.state, &Op::Unsplit(0))), ("pane taken out", action(&w.state, &Op::RemovePane(at)))];
        for (what, act) in acts { let Some(act) = act else { println!("PROBE hand {name} {what}: no action"); continue };
            for _ in 0..3 { let mut s = w.state.clone(); let now = w.now + 1_000; let ok = s.apply(act.clone(), now, &w.ids).is_ok(); let lost = lost_for_good(&w.state, &act, &s, now);
                println!("PROBE hand {name} {what}: ok={ok} {act:?} lost={lost:?} address still open={} open={:?} recently closed={:?}", lost.iter().all(|l| s.tabs.values().any(|t| t.url == w.state.tabs[l].url)), show(&s), s.closed.tabs.iter().map(|c| format!("{:?} {}", c.tab_id, c.tab.url)).collect::<Vec<_>>()); }
        }
    }
}
