use std::collections::BTreeMap;

use ardia_state::actions::{Action, NewTab, ProfilePatch};
use ardia_state::model::TabPin;
use ardia_state::windows::WindowKind;
use ardia_state::{BrowserState, GroupId, ProfileId, TabId, WindowId};
use rayon::prelude::*;

use super::adapters::pinned::{main_windows, open_tabs::closed_open_tabs, pinned_members};
use super::join_claims_tests::{assert_no_key_names_two, joined_with_old_keys, show, sync_all};
use super::tests::{Mac, open_win};

const HOME: &str = "https://mail.example/";
const RENAMED: &str = "https://renamed.example/";

fn profile() -> ProfileId {
    ProfileId::new("default")
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Unpin,
    Pin,
    MakeFolder,
    Ungroup,
    JoinFolder,
    LeaveFolder,
    Move,
    MoveFolder,
    Open,
    Close,
    Reopen,
    Show,
    OpenWindow,
    CloseWindow,
    Sync,
}

const KINDS: [Kind; 24] = [
    Kind::Unpin,
    Kind::Unpin,
    Kind::Unpin,
    Kind::Pin,
    Kind::Pin,
    Kind::MakeFolder,
    Kind::Ungroup,
    Kind::Ungroup,
    Kind::JoinFolder,
    Kind::LeaveFolder,
    Kind::Move,
    Kind::MoveFolder,
    Kind::Open,
    Kind::Close,
    Kind::Reopen,
    Kind::Show,
    Kind::Show,
    Kind::OpenWindow,
    Kind::CloseWindow,
    Kind::Sync,
    Kind::Sync,
    Kind::Sync,
    Kind::Sync,
    Kind::Sync,
];

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 >> 40).unwrap() % sides
    }

    fn pick<T: Clone>(&mut self, from: &[T]) -> Option<T> {
        (!from.is_empty()).then(|| from[self.roll(from.len())].clone())
    }
}

fn action(s: &BrowserState, kind: Kind, dice: &mut Dice) -> Option<Action> {
    let members = pinned_members(s);
    let mut tabs: Vec<TabId> = s.tabs.keys().cloned().collect();
    tabs.sort();
    let is_pin = |id: &&TabId| s.tabs[*id].pin.is_some() || members.contains(*id);
    let pins: Vec<TabId> = tabs.iter().filter(is_pin).cloned().collect();
    let mut groups: Vec<GroupId> = s.groups.keys().cloned().collect();
    groups.sort();
    let windows: Vec<WindowId> = main_windows(s).iter().map(|w| w.id.clone()).collect();
    Some(match kind {
        Kind::Unpin => {
            let tab = dice.pick(&pins)?;
            if members.contains(&tab) {
                Action::RemoveFromGroups { tabs: vec![tab] }
            } else {
                Action::SetPin { tab, pin: None }
            }
        }
        Kind::Pin => Action::SetPin {
            tab: dice.pick(&tabs)?,
            pin: Some(dice.pick(&[TabPin::TILE, TabPin::Row])?),
        },
        Kind::MakeFolder => Action::GroupTabs {
            tabs: vec![dice.pick(&tabs)?],
            name: "Made".into(),
            pinned: dice.roll(3) > 0,
        },
        Kind::Ungroup => Action::Ungroup {
            group: dice.pick(&groups)?,
        },
        Kind::JoinFolder => Action::AddToGroup {
            group: dice.pick(&groups)?,
            tabs: vec![dice.pick(&tabs)?],
        },
        Kind::LeaveFolder => Action::RemoveFromGroups {
            tabs: vec![dice.pick(&tabs)?],
        },
        Kind::Move => Action::MoveTabs {
            tabs: vec![dice.pick(&tabs)?],
            window: dice.pick(&windows)?,
            before: None,
        },
        Kind::MoveFolder => Action::MoveGroupToWindow {
            group: dice.pick(&groups)?,
            window: dice.pick(&windows)?,
        },
        Kind::Open => Action::NewTab {
            window: dice.pick(&windows)?,
            tab: NewTab {
                url: Some("https://plain.example/".into()),
                ..NewTab::default()
            },
        },
        Kind::Close => Action::CloseTabs {
            tabs: vec![dice.pick(&tabs)?],
            last_closes_window: false,
        },
        Kind::Reopen => Action::ReopenClosed { window: None },
        Kind::Show => Action::ActivateTab {
            tab: dice.pick(&tabs)?,
        },
        Kind::OpenWindow if windows.len() < 3 => Action::OpenWindow {
            kind: WindowKind::Main,
            profile: Some(profile()),
            url: None,
            frame: None,
        },
        Kind::CloseWindow if windows.len() > 1 => Action::CloseWindow {
            window: dice.pick(&windows)?,
        },
        Kind::OpenWindow | Kind::CloseWindow | Kind::Sync => return None,
    })
}

fn act(m: &Mac, action: Action) -> bool {
    let before = m.store.snapshot();
    let done = m.store.dispatch(action).is_ok();
    let after = m.store.snapshot();
    m.engine.note_pin_choices(&before, &after);
    let closed = closed_open_tabs(&before, &after, false);
    m.engine.record_open_tab_closes(&closed);
    done
}

#[derive(Debug, PartialEq)]
enum Keys {
    Distinct,
    LeftInTwoWindows,
    Shared(String),
}

fn keys(s: &BrowserState) -> Keys {
    let members = pinned_members(s);
    let mut held: BTreeMap<(&str, &str), Vec<(&WindowId, bool)>> = BTreeMap::new();
    for t in s.tabs.values() {
        let pinned = t.pin.is_some() || members.contains(&t.id);
        let holders = held.entry(("page", t.pin_key())).or_default();
        holders.push((&t.window_id, pinned));
    }
    for g in s.groups.values() {
        let holders = held.entry(("folder", g.pin_key())).or_default();
        holders.push((&g.window_id, g.pinned));
    }
    let mut left_open = false;
    for (what, holders) in &held {
        let pinned = holders.iter().filter(|(_, pinned)| *pinned).count();
        let mut windows: Vec<&WindowId> = holders.iter().map(|(w, _)| *w).collect();
        windows.sort();
        windows.dedup();
        let one_each = windows.len() == holders.len();
        if !one_each || (pinned > 0 && pinned < holders.len()) {
            return Keys::Shared(format!("{what:?}: {holders:?}"));
        }
        left_open |= pinned == 0 && holders.len() > 1;
    }
    if left_open {
        Keys::LeftInTwoWindows
    } else {
        Keys::Distinct
    }
}

fn sync_open_tabs(m: &Mac) {
    let patch = ProfilePatch {
        sync_tabs: Some(true),
        ..ProfilePatch::default()
    };
    let profile = profile();
    let update = Action::UpdateProfile { profile, patch };
    m.store.dispatch(update).unwrap();
}

fn play(seed: u64) {
    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    for _ in 0..6 {
        dice.roll(2);
    }
    let pin = [TabPin::TILE, TabPin::Row][dice.roll(2)].clone();
    let (macs, _folders) = joined_with_old_keys(&pin);
    let mut played = vec![format!("seed {seed}, {pin:?}")];
    if dice.roll(2) == 0 {
        macs.iter().for_each(sync_open_tabs);
        played.push("open tabs synced".into());
    }
    if dice.roll(4) > 0 {
        show(&macs[1], HOME);
        show(&macs[2], RENAMED);
    }
    if dice.roll(2) == 0 {
        open_win(&macs[1].store, &profile(), None);
        played.push("two windows".into());
    }
    sync_all(&macs);
    for _ in 0..12 {
        let kind = dice.pick(&KINDS).unwrap();
        if matches!(kind, Kind::Sync) {
            sync_all(&macs);
            played.push("Sync".into());
        } else {
            let at = dice.roll(macs.len());
            let state = macs[at].store.snapshot();
            let Some(action) = action(&state, kind, &mut dice) else {
                continue;
            };
            let shown = format!("{at}: {action:?}");
            if !act(&macs[at], action) {
                continue;
            }
            played.push(shown);
        }
        let now = macs.each_ref().map(|m| keys(&m.store.snapshot()));
        if now.contains(&Keys::LeftInTwoWindows) {
            return;
        }
        for (m, keys) in macs.iter().zip(now) {
            assert_eq!(keys, Keys::Distinct, "{}: {played:#?}", m.name);
        }
        if matches!(kind, Kind::Sync) {
            assert_no_key_names_two(&macs, &format!("{played:#?}"));
        }
    }
}

#[test]
fn no_two_pins_pages_or_folders_ever_share_a_key_after_old_keys_arrive() {
    (1..=96).into_par_iter().for_each(play);
}
