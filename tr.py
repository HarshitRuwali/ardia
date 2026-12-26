p='crates/ardia-state/tests/integration/profile_moves.rs'; s=open(p).read()
i=s.index('fn a_page_whose_tab_merges_into_a_twin'); t=s[i:]
a='    p.w.act(Action::DropTabsInProfile {\n        tabs,\n'; assert t.count(a)==1
t=t.replace(a,'''    println!("Q moving {tabs:?}");
    show(&p.w.state, "before");
    for off in [true, false] {
        let mut c = World::from_state(p.w.state.clone());
        c.now = p.w.now; c.ids = ardia_state::ids::IdGen::with_launch("pair");
        ardia_state::FIX_OFF.with(|x| x.set(off));
        c.act(Action::DropTabsInProfile { tabs: tabs.clone(), profile: p.home.clone(), before: None, lane: ProfileLane::List(None) });
        ardia_state::FIX_OFF.with(|x| x.set(false));
        show(&c.state, if off { "main" } else { "branch" });
    }
'''+a)
h='''fn show(s: &ardia_state::state::BrowserState, at: &str) { for t in s.tabs.values() { println!("Q {at} {} {} {} {:?} {} home {:?} key {} {:?} pinned-group {}", t.id, t.window_id, t.profile_id, t.pin, t.url, t.pinned_url, t.pin_key(), t.page.kind, s.groups.values().any(|g| g.pinned && g.tab_ids.contains(&t.id))); } println!("Q {at} closed {:?}", s.closed.tabs.iter().map(|c| (c.tab.url.clone(), c.tab.profile_id.clone())).collect::<Vec<_>>()); }
'''
j=s.rindex('#[test]',0,i); open(p,'w').write(s[:j]+h+s[j:i]+t)
