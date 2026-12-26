
#[test]
fn moving_a_shared_top_app_keeps_it_in_both_profiles() {
    let (mut w, moved, work) = sharing_spaces();
    let home = w.default_profile();
    let page = w.order(&moved)[0].clone();
    w.act(Action::Navigate {
        tab: page.clone(),
        input: "https://mail.test/".into(),
    });
    w.set_pin(&page, Some(ardia_state::model::TabPin::TILE));
    w.tab_in(&moved, &work, "https://news.test/");
    let tile = mail_tiles(&w, &moved, &home).remove(0);
    w.act(Action::MoveTabsToProfile {
        tabs: vec![tile],
        profile: work.clone(),
        before: None,
        background: true,
    });
    let left = [&home, &work].map(|profile| mail_tiles(&w, &moved, profile).len());
    assert_ne!(left, [0, 0], "the Top App is gone from both profiles");
}

#[test]
fn deleting_a_windows_last_pinned_folder_of_a_hidden_profile_removes_it_everywhere() {
    for close in [false, true] {
        let mut w = World::new();
        let home = w.default_profile();
        let work = w.create_profile("Work");
        let one = w.open();
        let first = w.order(&one)[0].clone();
        w.act(Action::Navigate {
            tab: first.clone(),
            input: "https://a.test/".into(),
        });
        w.act(Action::GroupTabs {
            tabs: vec![first],
            name: "Folder".into(),
            pinned: true,
        });
        let two = w.open();
        w.tab_in(&one, &work, "https://news.test/");
        w.act(Action::SwitchProfile {
            window: one.clone(),
            profile: work.clone(),
        });
        let folder = w.state.groups.values().find(|g| g.window_id == one);
        let group = folder.expect("the folder").id.clone();
        w.act(if close {
            Action::CloseGroup { group }
        } else {
            Action::DeleteGroup { group }
        });
        let left = w.state.groups.values().filter(|g| g.window_id == two);
        assert_eq!(left.count(), 0, "close {close} {home}: window 2 keeps the folder");
    }
}
