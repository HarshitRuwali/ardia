use crate::common::{World, check_invariants, reloaded};
use ardia_state::actions::{Action, PageUpdate};
use ardia_state::ids::{IdGen, TabId, WindowId};
use ardia_state::model::TabPin;
use ardia_state::settings::SettingsPatch;
use std::collections::BTreeMap;

const PAGES: [&str; 3] = ["https://a.test/", "https://b.test/", "https://pin.test/"];

fn launch(world: &World, n: u32, unloaded: bool) -> World {
    let mut next = World::from_state(reloaded(&world.state, world.now + 60_000));
    next.ids = IdGen::with_launch(format!("launch{n}"));
    next.now = world.now + 60_000;
    next.act(Action::UpdateSettings {
        patch: SettingsPatch::new().set("restoreTabsUnloaded", unloaded),
        from_sync: false,
    });
    next
}

fn load(world: &mut World, tab: &TabId) {
    let url = world.state.tabs[tab].url.clone();
    let update = PageUpdate {
        engine_tab_id: Some(Some(format!("{tab}-page"))),
        url: Some(url),
        ..PageUpdate::default()
    };
    world.act(Action::UpdatePage { tab: tab.clone(), update });
}

fn tabs(world: &World, window: &WindowId) -> Vec<TabId> {
    let listed = &world.state.windows[window].tab_ids;
    let ours = |id: &&TabId| PAGES.contains(&world.state.tabs[*id].url.as_str());
    listed.iter().filter(ours).cloned().collect()
}

fn keys(world: &World, window: &WindowId) -> BTreeMap<String, Option<String>> {
    let tab = |id: &TabId| &world.state.tabs[id];
    let key = |id: &TabId| tab(id).page.pending_restore().map(str::to_owned);
    tabs(world, window).iter().map(|id| (tab(id).url.clone(), key(id))).collect()
}

fn close_and_reopen(mut world: World, window: &WindowId, last: bool, n: u32) -> (World, WindowId) {
    let other = (!last).then(|| world.open());
    world.act(Action::CloseWindow { window: window.clone() });
    let Some(other) = other else {
        let unloaded = world.state.settings.restore_tabs_unloaded;
        let mut world = launch(&world, n, unloaded);
        let reopened = world.act(Action::OpenLastWindowOrNew).window.unwrap();
        return (world, reopened);
    };
    world.act(Action::ReopenClosed { window: Some(other.clone()) });
    let reopened = world.state.window_order.iter().find(|w| **w != other).cloned().unwrap();
    world.act(Action::CloseWindow { window: other });
    (world, reopened)
}

#[test]
fn a_closed_window_brings_every_tab_back_under_the_key_its_history_was_saved_under() {
    for (last, unloaded) in [(true, true), (true, false), (false, true), (false, false)] {
        let case = format!("last window {last}, restoreTabsUnloaded {unloaded}");
        let mut world = World::new();
        world.set_setting("restoreSession", true);
        let window = world.open();
        for url in PAGES {
            let tab = world.open_tab(&window, url);
            load(&mut world, &tab);
        }
        let by_url = |world: &World, window: &WindowId, url: &str| {
            let mut found = tabs(world, window).into_iter();
            found.find(|id| world.state.tabs[id].url == url).unwrap()
        };
        let pin = by_url(&world, &window, PAGES[2]);
        world.set_pin(&pin, Some(TabPin::Row));
        let mut world = launch(&world, 1, unloaded);
        let mut window = world.state.window_order[0].clone();
        let first = by_url(&world, &window, PAGES[0]);
        load(&mut world, &first);
        let saved: BTreeMap<String, Option<String>> = tabs(&world, &window)
            .iter()
            .map(|id| (world.state.tabs[id].url.clone(), Some(id.to_string())))
            .collect();
        for n in 2..5 {
            (world, window) = close_and_reopen(world, &window, last, n);
            check_invariants(&world.state);
            assert_eq!(keys(&world, &window), saved, "{case}, round {n}");
        }
        for tab in tabs(&world, &window) {
            load(&mut world, &tab);
        }
        let own: BTreeMap<String, Option<String>> = tabs(&world, &window)
            .iter()
            .map(|id| (world.state.tabs[id].url.clone(), Some(id.to_string())))
            .collect();
        (world, window) = close_and_reopen(world, &window, last, 5);
        assert_eq!(keys(&world, &window), own, "{case}: loaded tabs saved under their own ids");
    }
}
