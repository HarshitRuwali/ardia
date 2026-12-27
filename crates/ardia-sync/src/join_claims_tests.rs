use std::collections::{BTreeMap, BTreeSet};

use ardia_state::actions::{Action, GroupPatch, NewTab, PageUpdate};
use ardia_state::model::TabPin;
use ardia_state::sync_engine::scope::{ExtractContext, ScopeState};
use ardia_state::{BrowserState, ProfileId};

use super::tests::{Mac, mac, open_win, pstr, tmp};

const TILES: [&str; 2] = ["https://mail.example/", "https://chat.example/channels/@me"];
const GROUP: &str = "Work";
const MEMBER: &str = "https://docs.example/";

fn profile() -> ProfileId {
    ProfileId::new("default")
}

fn set_up(m: &Mac, tiles: &[&str], group: bool) {
    let shown = m
        .store
        .snapshot()
        .main_window_for(Some(&profile()))
        .cloned();
    let win = shown.unwrap_or_else(|| open_win(&m.store, &profile(), None));
    let open = |url: &str| {
        let tab = NewTab {
            url: Some(url.into()),
            ..NewTab::default()
        };
        let act = Action::NewTab {
            window: win.clone(),
            tab,
        };
        m.store.dispatch(act).unwrap().tab.unwrap()
    };
    for url in tiles {
        let tab = open(url);
        let pin = Some(TabPin::TILE);
        m.store.dispatch(Action::SetPin { tab, pin }).unwrap();
    }
    if group {
        let tabs = vec![open(MEMBER)];
        let name = GROUP.to_owned();
        let act = Action::GroupTabs {
            tabs,
            name,
            pinned: true,
        };
        m.store.dispatch(act).unwrap();
    }
}

#[derive(Debug, PartialEq)]
struct Area {
    pins: BTreeMap<String, BTreeSet<String>>,
    groups: BTreeMap<String, BTreeSet<String>>,
}

fn area(s: &BrowserState) -> Area {
    let mine = |p: &ProfileId| *p == profile();
    let pinned_groups = || {
        s.groups
            .values()
            .filter(|g| g.pinned && mine(&g.profile_id))
    };
    let members: BTreeSet<&str> = pinned_groups()
        .flat_map(|g| g.tab_ids.iter().map(|t| t.as_str()))
        .collect();
    let mut pins: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for t in s.tabs.values().filter(|t| mine(&t.profile_id)) {
        if t.pin.is_some() || members.contains(t.id.as_str()) {
            let keys = pins.entry(t.pin_home().to_owned()).or_default();
            keys.insert(t.pin_key().to_owned());
        }
    }
    let mut groups: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for g in pinned_groups() {
        let keys = groups.entry(g.name.clone()).or_default();
        keys.insert(g.pin_key().to_owned());
    }
    Area { pins, groups }
}

fn join(a_tiles: &[&str], a_group: bool, b_tiles: &[&str], b_group: bool, a_first: bool) {
    let (folder, a, b) = (tmp(), mac("pc-a"), mac("pc-b"));
    set_up(&a, a_tiles, a_group);
    set_up(&b, b_tiles, b_group);
    let path = pstr(folder.path());
    a.engine.turn_on(&path).unwrap();
    a.cycles(2);
    b.engine.enter_phrase(&path, &a.words()).unwrap();
    for i in 0..10 {
        let (first, second) = if a_first == (i % 2 == 0) {
            (&a, &b)
        } else {
            (&b, &a)
        };
        first.cycles(1);
        second.cycles(1);
    }
    let case = format!("A {a_tiles:?} group {a_group}, B {b_tiles:?} group {b_group}");
    let (on_a, on_b) = (area(&a.store.snapshot()), area(&b.store.snapshot()));
    assert_eq!(on_a, on_b, "{case}: the two computers disagree");
    let expected: BTreeSet<&str> = a_tiles.iter().chain(b_tiles).copied().collect();
    for url in &expected {
        let keys = on_a.pins.get(*url).map_or(0, BTreeSet::len);
        assert_eq!(keys, 1, "{case}: {url} is pinned {keys} times: {on_a:?}");
    }
    let grouped = usize::from(a_group || b_group);
    let groups = on_a.groups.get(GROUP).map_or(0, BTreeSet::len);
    assert_eq!(groups, grouped, "{case}: {GROUP} is there {groups} times");
    let members = on_a.pins.get(MEMBER).map_or(0, BTreeSet::len);
    assert_eq!(members, grouped, "{case}: its tab is there {members} times");
    assert_eq!(
        on_a.pins.len(),
        expected.len() + grouped,
        "{case}: {on_a:?}"
    );
}

#[test]
fn two_computers_with_the_same_pins_and_group_end_with_one_of_each() {
    join(&TILES, true, &TILES, true, false);
}

#[test]
fn every_overlap_of_pins_and_groups_joins_without_duplicates_or_losses() {
    let subsets: [&[&str]; 4] = [&[], &TILES[..1], &TILES[1..], &TILES];
    for a_tiles in subsets {
        for b_tiles in subsets {
            for (a_group, b_group) in [(false, false), (true, false), (false, true), (true, true)] {
                for a_first in [false, true] {
                    join(a_tiles, a_group, b_tiles, b_group, a_first);
                }
            }
        }
    }
}

fn open_tabs(s: &BrowserState) -> BTreeMap<String, usize> {
    let mut urls: BTreeMap<String, usize> = BTreeMap::new();
    for t in s.tabs.values() {
        if t.profile_id == profile() && t.pin.is_none() && t.url.starts_with("https://open.") {
            *urls.entry(t.url.clone()).or_default() += 1;
        }
    }
    urls
}

#[test]
fn a_computer_joining_one_that_syncs_open_tabs_keeps_one_of_each_tab_both_had() {
    use ardia_state::actions::ProfilePatch;
    let (folder, a, b) = (tmp(), mac("pc-a"), mac("pc-b"));
    let shared = ["https://open.example/a", "https://open.example/b"];
    for m in [&a, &b] {
        let win = open_win(&m.store, &profile(), Some(shared[0]));
        let tab = NewTab {
            url: Some(shared[1].into()),
            ..NewTab::default()
        };
        m.store
            .dispatch(Action::NewTab { window: win, tab })
            .unwrap();
    }
    let path = pstr(folder.path());
    a.engine.turn_on(&path).unwrap();
    a.cycles(1);
    let patch = ProfilePatch {
        sync_tabs: Some(true),
        ..ProfilePatch::default()
    };
    let act = Action::UpdateProfile {
        profile: profile(),
        patch,
    };
    a.store.dispatch(act).unwrap();
    assert!(a.engine.set_open_tabs_synced(&profile(), true));
    a.cycles(2);
    b.engine.enter_phrase(&path, &a.words()).unwrap();
    for _ in 0..10 {
        b.cycles(1);
        a.cycles(1);
    }
    let synced = b.store.snapshot().profiles[&profile()].sync_tabs;
    assert!(synced, "the joining computer took the open tabs switch");
    let expected: BTreeMap<String, usize> = shared.iter().map(|u| ((*u).to_owned(), 1)).collect();
    assert_eq!(open_tabs(&b.store.snapshot()), expected);
    assert_eq!(open_tabs(&a.store.snapshot()), expected);
}

#[test]
fn every_profile_adapter_keyed_by_this_computers_ids_waits_until_the_scope_joins() {
    use super::adapters::pinned::open_tabs::OPEN_TABS;
    use super::adapters::pinned::{
        GROUP_LOOK, PIN_HOME, PIN_LETTERS, PIN_ORDER, PIN_ROW, TILE_FOLDER,
    };
    use super::adapters::{self, BOOKMARK, DEVICE_TABS, HISTORY, SEND, extensions::EXTENSION};
    use ardia_state::actions::ProfilePatch;
    let local_ids = [
        "pin",
        TILE_FOLDER,
        PIN_ROW,
        PIN_ORDER,
        GROUP_LOOK,
        PIN_HOME,
        PIN_LETTERS,
        OPEN_TABS,
    ];
    let shared_ids = [
        BOOKMARK,
        HISTORY,
        ardia_sync_protocol::logins::PASSWORD_PREFIX,
        EXTENSION,
        DEVICE_TABS,
        SEND,
    ];
    let (folder, a) = (tmp(), mac("pc-a"));
    a.engine.turn_on(&pstr(folder.path())).unwrap();
    a.cycles(1);
    let patch = ProfilePatch {
        sync_tabs: Some(true),
        ..ProfilePatch::default()
    };
    let act = Action::UpdateProfile {
        profile: profile(),
        patch,
    };
    a.store.dispatch(act).unwrap();
    assert!(a.engine.set_open_tabs_synced(&profile(), true));
    let inner = a.engine.inner.lock();
    let device = inner.doc.lock().device_id.clone().unwrap();
    let cx = a.engine.context(&inner, &device, None);
    let mut list = adapters::profile_adapters(&cx, &profile(), false, true);
    let joining = ScopeState {
        await_remote: Some(true),
        ..ScopeState::default()
    };
    let joined = ScopeState {
        joined: true,
        ..ScopeState::default()
    };
    let now = ardia_state::store::now_ms();
    let mut seen = BTreeSet::new();
    for adapter in &mut list {
        let prefix = adapter.prefix().to_owned();
        seen.insert(prefix.clone());
        if local_ids.contains(&prefix.as_str()) {
            assert!(
                adapter
                    .extract(&ExtractContext::new(&joining, now))
                    .is_none(),
                "{prefix} records are keyed by this computer's tab and group ids, so it must \
                 publish nothing while the scope joins another computer and claim matching remote \
                 records instead of publishing duplicates"
            );
        } else {
            assert!(
                shared_ids.contains(&prefix.as_str()),
                "{prefix} is a new profile adapter: list it with the adapters keyed by ids every \
                 computer shares, or with the ones keyed by this computer's ids (which must wait \
                 until the scope joins)"
            );
        }
        if prefix == "pin" {
            let after = adapter.extract(&ExtractContext::new(&joined, now));
            assert!(after.is_some(), "a joined scope publishes its pins");
        }
    }
    assert!(local_ids.iter().all(|p| seen.contains(*p)), "{seen:?}");
}

fn window_of(m: &Mac) -> ardia_state::WindowId {
    let shown = m
        .store
        .snapshot()
        .main_window_for(Some(&profile()))
        .cloned();
    shown.unwrap_or_else(|| open_win(&m.store, &profile(), None))
}

fn open_in(m: &Mac, url: &str) -> ardia_state::TabId {
    let tab = NewTab {
        url: Some(url.into()),
        ..NewTab::default()
    };
    let act = Action::NewTab {
        window: window_of(m),
        tab,
    };
    m.store.dispatch(act).unwrap().tab.unwrap()
}

fn pin_as(m: &Mac, url: &str, pin: TabPin) -> ardia_state::TabId {
    let tab = open_in(m, url);
    let act = Action::SetPin {
        tab: tab.clone(),
        pin: Some(pin),
    };
    m.store.dispatch(act).unwrap();
    tab
}

fn pinned_group(m: &Mac, name: &str, urls: &[&str]) {
    let tabs = urls.iter().map(|u| open_in(m, u)).collect();
    let act = Action::GroupTabs {
        tabs,
        name: name.to_owned(),
        pinned: true,
    };
    m.store.dispatch(act).unwrap();
}

fn joined(set_a: impl Fn(&Mac), set_b: impl Fn(&Mac)) -> (Mac, Mac, tempfile::TempDir) {
    let (folder, a, b) = (tmp(), mac("pc-a"), mac("pc-b"));
    set_a(&a);
    set_b(&b);
    let path = pstr(folder.path());
    a.engine.turn_on(&path).unwrap();
    a.cycles(2);
    b.engine.enter_phrase(&path, &a.words()).unwrap();
    for _ in 0..10 {
        b.cycles(1);
        a.cycles(1);
    }
    (a, b, folder)
}

fn homes(m: &Mac) -> BTreeMap<String, usize> {
    area(&m.store.snapshot())
        .pins
        .into_iter()
        .map(|(home, keys)| (home, keys.len()))
        .collect()
}

#[test]
fn a_pin_away_from_home_is_matched_by_its_home_not_the_page_it_shows() {
    let (home, page) = ("https://home.example/", "https://page.example/");
    let (a, b, _folder) = joined(
        |a| {
            pin_as(a, page, TabPin::TILE);
        },
        |b| {
            let tab = pin_as(b, home, TabPin::TILE);
            let update = ardia_state::actions::PageUpdate {
                url: Some(page.into()),
                ..Default::default()
            };
            b.store
                .dispatch(Action::UpdatePage { tab, update })
                .unwrap();
        },
    );
    let expected = BTreeMap::from([(home.to_owned(), 1), (page.to_owned(), 1)]);
    assert_eq!(homes(&b), expected, "the joining computer kept both pins");
    assert_eq!(homes(&a), expected, "the other computer got the second pin");
}

#[test]
fn a_claimed_pinned_group_keeps_the_members_only_the_joining_computer_had() {
    let (shared, only_a, only_b) = (
        "https://shared.example/",
        "https://only-a.example/",
        "https://only-b.example/",
    );
    let (a, b, _folder) = joined(
        |a| pinned_group(a, GROUP, &[shared, only_a]),
        |b| pinned_group(b, GROUP, &[shared, only_b]),
    );
    let expected = BTreeMap::from([
        (only_a.to_owned(), 1),
        (only_b.to_owned(), 1),
        (shared.to_owned(), 1),
    ]);
    for m in [&a, &b] {
        let here = area(&m.store.snapshot());
        assert_eq!(homes(m), expected, "{}: {here:?}", m.name);
        assert_eq!(here.groups[GROUP].len(), 1, "{}: {here:?}", m.name);
    }
}

#[test]
fn a_claimed_pin_takes_the_row_the_other_computer_put_it_in() {
    let url = "https://row.example/";
    let (a, b, _folder) = joined(
        |a| {
            pin_as(a, url, TabPin::Row);
        },
        |b| {
            pin_as(b, url, TabPin::TILE);
        },
    );
    for m in [&a, &b] {
        let s = m.store.snapshot();
        let pins: Vec<_> = s
            .tabs
            .values()
            .filter(|t| t.url == url && t.pin.is_some())
            .map(|t| t.pin.clone())
            .collect();
        assert_eq!(pins, [Some(TabPin::Row)], "{}", m.name);
    }
}

#[test]
fn pins_on_two_routes_of_one_hash_routed_app_stay_two_pins() {
    let (inbox, settings) = (
        "https://app.example/#/inbox",
        "https://app.example/#/settings",
    );
    let (a, b, _folder) = joined(
        |a| {
            pin_as(a, inbox, TabPin::TILE);
        },
        |b| {
            pin_as(b, settings, TabPin::TILE);
        },
    );
    let expected = BTreeMap::from([(inbox.to_owned(), 1), (settings.to_owned(), 1)]);
    assert_eq!(homes(&b), expected, "the joining computer kept its route");
    assert_eq!(
        homes(&a),
        expected,
        "the other computer got the second route"
    );
}

fn group_named(m: &Mac, name: &str) -> ardia_state::GroupId {
    let s = m.store.snapshot();
    let group = s.groups.values().find(|g| g.name == name && g.pinned);
    group.expect("the pinned group").id.clone()
}

#[test]
fn a_claimed_pinned_group_keeps_the_nested_group_only_the_joining_computer_had() {
    let (shared, nested) = ("https://shared.example/", "https://project.example/");
    let (a, b, _folder) = joined(
        |a| pinned_group(a, GROUP, &[shared]),
        |b| {
            pinned_group(b, GROUP, &[shared]);
            pinned_group(b, "Projects", &[nested]);
            let act = Action::MoveGroup {
                group: group_named(b, "Projects"),
                before: None,
                pinned: true,
                parent: Some(group_named(b, GROUP)),
            };
            b.store.dispatch(act).unwrap();
            let s = b.store.snapshot();
            let projects = &s.groups[&group_named(b, "Projects")];
            let set_up = (projects.parent_id.clone(), projects.pinned);
            assert_eq!(
                set_up,
                (Some(group_named(b, GROUP)), true),
                "{:?}",
                area(&s)
            );
        },
    );
    for m in [&b, &a] {
        let s = m.store.snapshot();
        let here = area(&s);
        assert_eq!(here.groups[GROUP].len(), 1, "{}: {here:?}", m.name);
        let nested_groups = here.groups.get("Projects").map_or(0, BTreeSet::len);
        assert_eq!(nested_groups, 1, "{}: {here:?}", m.name);
        let projects = group_named(m, "Projects");
        let parent = s.groups[&projects].parent_id.clone();
        assert_eq!(parent, Some(group_named(m, GROUP)), "{}", m.name);
        let inside: Vec<&str> = s.groups[&projects]
            .tab_ids
            .iter()
            .map(|id| s.tabs[id].url.as_str())
            .collect();
        assert_eq!(inside, [nested], "{}: {here:?}", m.name);
    }
}

#[test]
fn a_nested_group_never_takes_the_place_of_a_top_level_group_with_its_name() {
    let (work, project) = ("https://work.example/", "https://project.example/");
    let (a, b, _folder) = joined(
        |a| pinned_group(a, "Projects", &[project]),
        |b| {
            pinned_group(b, GROUP, &[work]);
            pinned_group(b, "Projects", &[project]);
            let act = Action::MoveGroup {
                group: group_named(b, "Projects"),
                before: None,
                pinned: true,
                parent: Some(group_named(b, GROUP)),
            };
            b.store.dispatch(act).unwrap();
        },
    );
    for m in [&b, &a] {
        let s = m.store.snapshot();
        let here = area(&s);
        let groups = |name: &str| here.groups.get(name).map_or(0, BTreeSet::len);
        assert_eq!(groups(GROUP), 1, "{}: {here:?}", m.name);
        assert_eq!(groups("Projects"), 2, "{}: {here:?}", m.name);
        let work_id = group_named(m, GROUP);
        let parents: BTreeSet<Option<ardia_state::GroupId>> = s
            .groups
            .values()
            .filter(|g| g.name == "Projects" && g.pinned)
            .map(|g| g.parent_id.clone())
            .collect();
        assert_eq!(parents, BTreeSet::from([None, Some(work_id)]), "{}", m.name);
    }
}

fn nest_under(m: &Mac, child: &str, parent: &str) {
    let act = Action::MoveGroup {
        group: group_named(m, child),
        before: None,
        pinned: true,
        parent: Some(group_named(m, parent)),
    };
    m.store.dispatch(act).unwrap();
}

#[test]
fn a_claimed_nested_group_keeps_the_tabs_and_groups_only_the_joining_computer_had_inside_it() {
    let (work, project, extra, deep) = (
        "https://work.example/",
        "https://project.example/",
        "https://extra.example/",
        "https://deep.example/",
    );
    let (a, b, _folder) = joined(
        |a| {
            pinned_group(a, GROUP, &[work]);
            pinned_group(a, "Projects", &[project]);
            nest_under(a, "Projects", GROUP);
        },
        |b| {
            pinned_group(b, GROUP, &[work]);
            pinned_group(b, "Projects", &[project, extra]);
            nest_under(b, "Projects", GROUP);
            pinned_group(b, "Drafts", &[deep]);
            nest_under(b, "Drafts", "Projects");
        },
    );
    for m in [&b, &a] {
        let s = m.store.snapshot();
        let here = area(&s);
        let groups = |name: &str| here.groups.get(name).map_or(0, BTreeSet::len);
        assert_eq!(
            (groups(GROUP), groups("Projects"), groups("Drafts")),
            (1, 1, 1),
            "{}: {here:?}",
            m.name
        );
        let parent_of = |name: &str| s.groups[&group_named(m, name)].parent_id.clone();
        assert_eq!(
            parent_of("Projects"),
            Some(group_named(m, GROUP)),
            "{}",
            m.name
        );
        assert_eq!(
            parent_of("Drafts"),
            Some(group_named(m, "Projects")),
            "{}",
            m.name
        );
        let urls = |name: &str| -> BTreeSet<&str> {
            s.groups[&group_named(m, name)]
                .tab_ids
                .iter()
                .map(|id| s.tabs[id].url.as_str())
                .collect()
        };
        assert!(urls("Projects").contains(extra), "{}: {here:?}", m.name);
        assert!(urls("Drafts").contains(deep), "{}: {here:?}", m.name);
        assert_eq!(
            here.pins.values().map(BTreeSet::len).sum::<usize>(),
            4,
            "{}: {here:?}",
            m.name
        );
    }
}

#[test]
fn a_page_in_a_nested_group_never_takes_the_place_of_the_same_page_one_level_up() {
    let (work, page) = ("https://work.example/", "https://page.example/");
    let (a, b, _folder) = joined(
        |a| pinned_group(a, GROUP, &[work, page]),
        |b| {
            pinned_group(b, GROUP, &[work]);
            pinned_group(b, "Projects", &[page]);
            nest_under(b, "Projects", GROUP);
        },
    );
    for m in [&b, &a] {
        let s = m.store.snapshot();
        let here = area(&s);
        let groups = |name: &str| here.groups.get(name).map_or(0, BTreeSet::len);
        assert_eq!(
            (groups(GROUP), groups("Projects")),
            (1, 1),
            "{}: {here:?}",
            m.name
        );
        let projects = &s.groups[&group_named(m, "Projects")];
        assert_eq!(
            projects.parent_id,
            Some(group_named(m, GROUP)),
            "{}",
            m.name
        );
        let inside: Vec<&str> = projects
            .tab_ids
            .iter()
            .map(|id| s.tabs[id].url.as_str())
            .collect();
        assert_eq!(inside, [page], "{}: {here:?}", m.name);
        assert_eq!(here.pins[page].len(), 2, "{}: {here:?}", m.name);
    }
}

fn sync_both(a: &Mac, b: &Mac) {
    for _ in 0..4 {
        a.cycles(1);
        b.cycles(1);
    }
}

const RENAMED: &str = "https://renamed.example/";

pub(super) fn joined_with_old_keys(pin: &TabPin) -> ([Mac; 3], [tempfile::TempDir; 2]) {
    let (first, second) = (tmp(), tmp());
    let (a, b, c) = (mac("pc-a"), mac("pc-b"), mac("pc-c"));
    for m in [&a, &b] {
        set_up(m, &TILES[..1], true);
        let s = m.store.snapshot();
        let tab = s.tabs.values().find(|t| t.pin.is_some()).unwrap();
        let (tab, pin) = (tab.id.clone(), Some(pin.clone()));
        m.store.dispatch(Action::SetPin { tab, pin }).unwrap();
    }
    set_up(&c, &[], false);
    let path = pstr(first.path());
    b.engine.turn_on(&path).unwrap();
    b.cycles(2);
    c.engine.enter_phrase(&path, &b.words()).unwrap();
    sync_both(&c, &b);
    b.engine.stop(false);
    c.engine.stop(false);
    let s = c.store.snapshot();
    let tab = s.tabs.values().find(|t| t.pin.is_some()).unwrap();
    let tab = tab.id.clone();
    let update = PageUpdate {
        url: Some(RENAMED.into()),
        ..PageUpdate::default()
    };
    let page = Action::UpdatePage {
        tab: tab.clone(),
        update,
    };
    c.store.dispatch(page).unwrap();
    let url = Some(RENAMED.into());
    c.store.dispatch(Action::SetPinnedUrl { tab, url }).unwrap();
    let group = s.groups.values().find(|g| g.pinned).unwrap().id.clone();
    let patch = GroupPatch {
        name: Some("Team".into()),
        ..GroupPatch::default()
    };
    c.store
        .dispatch(Action::UpdateGroup { group, patch })
        .unwrap();

    let path = pstr(second.path());
    a.engine.turn_on(&path).unwrap();
    a.cycles(2);
    b.engine.enter_phrase(&path, &a.words()).unwrap();
    sync_both(&a, &b);
    c.engine.enter_phrase(&path, &a.words()).unwrap();
    let macs = [a, b, c];
    sync_all(&macs);
    (macs, [first, second])
}

pub(super) fn sync_all([a, b, c]: &[Mac; 3]) {
    for _ in 0..3 {
        sync_both(c, b);
        a.cycles(1);
    }
}

fn unpin(m: &Mac, home: &str) {
    let s = m.store.snapshot();
    let mut tabs = s.tabs.values();
    let tab = tabs.find(|t| t.pin.is_some() && t.pin_home() == home);
    let tab = tab.unwrap().id.clone();
    m.store.dispatch(Action::SetPin { tab, pin: None }).unwrap();
    m.engine.note_pin_choices(&s, &m.store.snapshot());
}

#[test]
fn a_pin_and_a_folder_matched_when_joining_stay_when_their_old_keys_arrive_from_another_computer() {
    let (macs, _folders) = joined_with_old_keys(&TabPin::TILE);
    let areas = macs.each_ref().map(|m| area(&m.store.snapshot()));
    assert_eq!(areas[0], areas[1]);
    assert_eq!(areas[1], areas[2]);
    let count = |of: &BTreeMap<String, BTreeSet<String>>| -> Vec<(String, usize)> {
        of.iter().map(|(k, v)| (k.clone(), v.len())).collect()
    };
    let mut pins = [(TILES[0], 1), (RENAMED, 1), (MEMBER, 2)];
    pins.sort_unstable();
    let pins: Vec<_> = pins.iter().map(|(k, n)| ((*k).to_owned(), *n)).collect();
    assert_eq!(count(&areas[0].pins), pins);
    let mut folders = [(GROUP.to_owned(), 1), ("Team".to_owned(), 1)];
    folders.sort_unstable();
    assert_eq!(count(&areas[0].groups), folders);
    for m in &macs {
        let s = m.store.snapshot();
        for g in s.groups.values().filter(|g| g.pinned) {
            let homes: Vec<&str> = g.tab_ids.iter().map(|t| s.tabs[t].pin_home()).collect();
            assert_eq!(homes, [MEMBER], "{}: {}", m.name, g.name);
        }
    }
}

pub(super) fn show(m: &Mac, home: &str) {
    let s = m.store.snapshot();
    let mut tabs = s.tabs.values();
    let tab = tabs.find(|t| t.pin.is_some() && t.pin_home() == home);
    let tab = tab.unwrap().id.clone();
    m.store.dispatch(Action::ActivateTab { tab }).unwrap();
}

pub(super) fn assert_no_key_names_two(macs: &[Mac; 3], when: &str) {
    let mut named: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for m in macs {
        let s = m.store.snapshot();
        let pages = s.tabs.values().map(|t| (t.pin_key(), t.pin_home()));
        let folders = s.groups.values().map(|g| (g.pin_key(), g.name.as_str()));
        for (key, name) in pages.chain(folders) {
            let names = named.entry(key.to_owned()).or_default();
            names.insert(name.to_owned());
        }
    }
    named.retain(|_, names| names.len() > 1);
    assert!(named.is_empty(), "{when}: {named:?}");
}

#[test]
fn pages_left_open_by_pins_that_swapped_keys_never_share_a_key() {
    let mail = (0, TILES[0]);
    let renamed = (2, RENAMED);
    for pin in [TabPin::TILE, TabPin::Row] {
        for windows in [1, 2] {
            for order in [[mail, renamed], [renamed, mail]] {
                let (macs, _folders) = joined_with_old_keys(&pin);
                show(&macs[0], TILES[0]);
                show(&macs[1], TILES[0]);
                show(&macs[2], RENAMED);
                if windows == 2 {
                    let page = Some("https://second.example/");
                    open_win(&macs[1].store, &profile(), page);
                }
                sync_all(&macs);
                for (at, home) in order {
                    unpin(&macs[at], home);
                    sync_all(&macs);
                    let when = format!("{pin:?}, {windows} windows, {home} unpinned");
                    for m in &macs {
                        let s = m.store.snapshot();
                        let mut tabs = s.tabs.values();
                        let pinned = tabs.any(|t| t.pin.is_some() && t.pin_home() == home);
                        assert!(!pinned, "{when}: {}", m.name);
                    }
                    assert_no_key_names_two(&macs, &when);
                }
            }
        }
    }
}

#[test]
fn a_folder_left_open_by_one_that_swapped_keys_never_shares_a_key() {
    for order in [[(0, GROUP), (2, "Team")], [(2, "Team"), (0, GROUP)]] {
        let (macs, _folders) = joined_with_old_keys(&TabPin::TILE);
        let folder = |m: &Mac, name: &str| {
            let s = m.store.snapshot();
            let found = s.groups.values().find(|g| g.pinned && g.name == name);
            found.map(|g| (g.id.clone(), g.tab_ids[0].clone())).unwrap()
        };
        for (at, name) in [(0, GROUP), (1, GROUP), (2, "Team")] {
            let (_, tab) = folder(&macs[at], name);
            let store = &macs[at].store;
            store.dispatch(Action::ActivateTab { tab }).unwrap();
        }
        let page = Some("https://second.example/");
        open_win(&macs[1].store, &profile(), page);
        sync_all(&macs);
        for (at, name) in order {
            let s = macs[at].store.snapshot();
            let (group, _) = folder(&macs[at], name);
            macs[at].store.dispatch(Action::Ungroup { group }).unwrap();
            macs[at]
                .engine
                .note_pin_choices(&s, &macs[at].store.snapshot());
            sync_all(&macs);
            assert_no_key_names_two(&macs, &format!("{name} ungrouped"));
        }
    }
}
