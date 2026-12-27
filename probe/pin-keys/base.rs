
use std::collections::{BTreeMap, BTreeSet};

use ardia_state::actions::{Action, GroupPatch, NewTab, PageUpdate, ProfilePatch};
use ardia_state::model::TabPin;
use ardia_state::{BrowserState, ProfileId, TabId};
use rayon::prelude::*;

use super::tests::{Mac, mac, open_win, pstr, tmp};

const MAIL: &str = "https://mail.example/";
const REN: &str = "https://renamed.example/";
const DOCS: &str = "https://docs.example/";
const DOCS2: &str = "https://docs2.example/";
const ALL: [&str; 4] = [MAIL, REN, DOCS, DOCS2];

fn p() -> ProfileId {
    ProfileId::new("default")
}
fn members(s: &BrowserState) -> std::collections::HashSet<TabId> {
    crate::adapters::pinned::pinned_members(s)
}
fn set_up(m: &Mac, row: bool) {
    let win = open_win(&m.store, &p(), None);
    let open = |url: &str| {
        let tab = NewTab { url: Some(url.into()), ..NewTab::default() };
        m.store.dispatch(Action::NewTab { window: win.clone(), tab }).unwrap().tab.unwrap()
    };
    let tab = open(MAIL);
    let pin = Some(if row { TabPin::Row } else { TabPin::TILE });
    m.store.dispatch(Action::SetPin { tab, pin }).unwrap();
    let tabs = vec![open(DOCS)];
    m.store.dispatch(Action::GroupTabs { tabs, name: "Work".into(), pinned: true }).unwrap();
    m.store.dispatch(Action::NewTab { window: win.clone(), tab: NewTab { url: Some("https://filler.example/".into()), ..NewTab::default() } }).unwrap();
}
fn show(s: &BrowserState) -> String {
    let mem = members(s);
    let mut v: Vec<String> = s.tabs.values().filter(|t| t.url.starts_with("http") && !t.url.contains("filler")).map(|t| {
        let k = if t.pin.is_some() { "PIN" } else if mem.contains(&t.id) { "MEMBER" } else { "open" };
        format!("{k}{} {} [{} key {}] {}", if t.page.has_page() { "+page" } else { "" }, t.url, t.id, t.pin_key(), t.window_id)
    }).collect();
    v.extend(s.groups.values().map(|g| format!("GROUP {} pinned {} [{} key {}] n{}", g.name, g.pinned, g.id, g.pin_key(), g.tab_ids.len())));
    v.sort();
    v.join(" ; ")
}
struct Fleet {
    m: [Mac; 3],
    _d: [tempfile::TempDir; 2],
}
impl Fleet {
    fn sync(&self, n: usize) {
        for _ in 0..n {
            for i in [2, 1, 0, 1] {
                self.m[i].cycles(1);
            }
        }
    }
    fn ot(&self) {
        for m in &self.m {
            let patch = ProfilePatch { sync_tabs: Some(true), ..ProfilePatch::default() };
            m.store.dispatch(Action::UpdateProfile { profile: p(), patch }).unwrap();
            m.engine.set_open_tabs_synced(&p(), true);
        }
        self.sync(3);
    }
}
fn find(m: &Mac, url: &str, pinned: Option<bool>, page: Option<bool>) -> Option<TabId> {
    let s = m.store.snapshot();
    let mem = members(&s);
    let mut v: Vec<_> = s.tabs.values().filter(|t| (t.url == url || (t.pin_home() == url && (t.pin.is_some() || mem.contains(&t.id))))
        && pinned.is_none_or(|w| w == (t.pin.is_some() || mem.contains(&t.id)))
        && page.is_none_or(|w| w == t.page.has_page())).map(|t| t.id.clone()).collect();
    v.sort();
    v.into_iter().next()
}
fn load(m: &Mac, url: &str) -> bool {
    let Some(tab) = find(m, url, None, None) else { return false };
    m.store.dispatch(Action::ActivateTab { tab: tab.clone() }).is_ok()
}
fn unpin(m: &Mac, url: &str) -> bool {
    let s = m.store.snapshot();
    let mem = members(&s);
    let Some(tab) = find(m, url, Some(true), Some(true)).or_else(|| find(m, url, Some(true), None)) else { return false };
    let act = if mem.contains(&tab) { Action::RemoveFromGroups { tabs: vec![tab] } } else { Action::SetPin { tab, pin: None } };
    m.store.dispatch(act).unwrap();
    true
}
fn close(m: &Mac, url: &str) -> bool {
    let Some(tab) = find(m, url, Some(false), Some(true)).or_else(|| find(m, url, Some(false), None)) else { return false };
    m.store.dispatch(Action::CloseTabs { tabs: vec![tab], last_closes_window: false }).unwrap();
    true
}
fn other_window(m: &Mac) {
    let s = m.store.snapshot();
    let mains = crate::adapters::pinned::main_windows(&s);
    if mains.len() < 2 {
        open_win(&m.store, &p(), Some("https://filler2.example/"));
        return;
    }
    let home = crate::adapters::pinned::home_window(&s, &p());
    let w = mains.iter().find(|w| Some(&w.id) != home.as_ref()).unwrap().id.clone();
    let _ = m.store.dispatch(Action::FocusWindow { window: w });
}
fn wire(m: &Mac) {
    use ardia_state::Topics;
    let topics = Topics::TABS | Topics::PROFILES | Topics::GROUPS | Topics::WINDOWS | Topics::PINS | Topics::FOCUS;
    let weak = std::sync::Arc::downgrade(&m.engine);
    let previous = std::sync::Mutex::new(m.store.snapshot().tab_diff_snapshot());
    let sub = m.store.subscribe(ardia_state::Interest::Topics(topics), move |update| {
        let Some(engine) = weak.upgrade() else { return };
        let next = update.state.tab_diff_snapshot();
        let prev = std::mem::replace(&mut *previous.lock().unwrap(), next);
        engine.note_pin_choices(&prev, &update.state);
        if !engine.enabled() { return; }
        let closes = crate::adapters::pinned::open_tabs::closed_open_tabs(&prev, &update.state, false);
        engine.record_open_tab_closes(&closes);
    });
    std::mem::forget(sub);
}
fn nest(m: &Mac) {
    let s = m.store.snapshot();
    let window = s.main_window_for(Some(&p())).cloned().unwrap();
    let tab = NewTab { url: Some("https://inner.example/".into()), ..NewTab::default() };
    let tab = m.store.dispatch(Action::NewTab { window, tab }).unwrap().tab.unwrap();
    m.store.dispatch(Action::GroupTabs { tabs: vec![tab], name: "Inner".into(), pinned: true }).unwrap();
    let s = m.store.snapshot();
    let id = |n: &str| s.groups.values().find(|g| g.name == n).unwrap().id.clone();
    m.store.dispatch(Action::MoveGroup { group: id("Inner"), before: None, pinned: true, parent: Some(id("Work")) }).unwrap();
}
fn fleet(row: bool, win2: bool, b_loads: bool) -> Fleet { fleet_of(row, win2, b_loads, false) }
fn fleet_of(row: bool, win2: bool, b_loads: bool, nested: bool) -> Fleet {
    let (first, second) = (tmp(), tmp());
    let (a, b, c) = (mac("pc-a"), mac("pc-b"), mac("pc-c"));
    for m in [&a, &b, &c] { wire(m); }
    set_up(&a, row);
    set_up(&b, row);
    if nested { nest(&a); nest(&b); }
    open_win(&c.store, &p(), Some("https://filler.example/"));
    let path = pstr(first.path());
    b.engine.turn_on(&path).unwrap();
    b.cycles(2);
    c.engine.enter_phrase(&path, &b.words()).unwrap();
    for _ in 0..4 { c.cycles(1); b.cycles(1); }
    b.engine.stop(false);
    c.engine.stop(false);
    for (from, to) in [(MAIL, REN), (DOCS, DOCS2)] {
        let tab = find(&c, from, Some(true), None).unwrap();
        c.store.dispatch(Action::ActivateTab { tab: tab.clone() }).unwrap();
        c.store.dispatch(Action::UpdatePage { tab: tab.clone(), update: PageUpdate { url: Some(to.into()), ..PageUpdate::default() } }).unwrap();
        c.store.dispatch(Action::SetPinnedUrl { tab, url: Some(to.into()) }).unwrap();
    }
    let s = c.store.snapshot();
    let group = s.groups.values().find(|g| g.pinned && g.name == "Work").unwrap().id.clone();
    c.store.dispatch(Action::UpdateGroup { group, patch: GroupPatch { name: Some("Team".into()), ..GroupPatch::default() } }).unwrap();
    if b_loads { load(&b, MAIL); load(&b, DOCS); }
    if win2 { other_window(&b); }
    let path = pstr(second.path());
    a.engine.turn_on(&path).unwrap();
    a.cycles(2);
    b.engine.enter_phrase(&path, &a.words()).unwrap();
    for _ in 0..4 { a.cycles(1); b.cycles(1); }
    c.engine.enter_phrase(&path, &a.words()).unwrap();
    let f = Fleet { m: [a, b, c], _d: [first, second] };
    f.sync(5);
    f
}
fn dump(tag: &str, f: &Fleet) {
    for (i, m) in f.m.iter().enumerate() {
        println!("REV {tag} | {} | {}", ["A", "B", "C"][i], show(&m.store.snapshot()));
    }
}

#[test]
fn rk_one_window_renamed_unpinned_first() {
    let f = fleet(false, false, true);
    dump("S2 start", &f);
    unpin(&f.m[2], REN);
    f.sync(4);
    dump("S2 C unpinned Renamed", &f);
    unpin(&f.m[0], MAIL);
    f.sync(4);
    dump("S2 A unpinned Mail", &f);
    f.ot();
    f.sync(3);
    dump("S2 open tab sync on", &f);
    println!("REV S2 closed on C: {}", close(&f.m[2], REN));
    f.sync(4);
    dump("S2 end", &f);
}
#[test]
fn rk_two_windows() {
    for row in [false, true] {
        for local in [false, true] {
            let f = fleet(row, true, true);
            f.ot();
            let tag = format!("S1 row={row} local={local}");
            dump(&format!("{tag} start"), &f);
            if local { unpin(&f.m[1], MAIL); } else { unpin(&f.m[0], MAIL); }
            f.sync(4);
            dump(&format!("{tag} Mail unpinned"), &f);
            unpin(&f.m[2], REN);
            f.sync(4);
            dump(&format!("{tag} Renamed unpinned on C"), &f);
            println!("REV {tag} closed on C: {}", close(&f.m[2], REN));
            f.sync(4);
            dump(&format!("{tag} end"), &f);
        }
    }
}

struct Rng(u64);
impl Rng {
    fn n(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n
    }
}
fn pins(s: &BrowserState) -> BTreeSet<String> {
    let mem = members(s);
    s.tabs.values().filter(|t| t.pin.is_some() || mem.contains(&t.id)).map(|t| t.pin_home().to_owned()).collect()
}
fn loaded(s: &BrowserState) -> BTreeSet<String> {
    s.tabs.values().filter(|t| t.page.has_page() && ALL.contains(&t.url.as_str())).map(|t| t.url.clone()).collect()
}
fn keys(s: &BrowserState) -> BTreeMap<String, BTreeSet<String>> {
    let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for t in s.tabs.values().filter(|t| ALL.contains(&t.url.as_str()) || ALL.contains(&t.pin_home())) {
        out.entry(t.pin_key().to_owned()).or_default().insert(t.pin_home().to_owned());
    }
    out
}
fn run(seed: u64) -> (Vec<String>, String) {
    let mut r = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
    for _ in 0..5 { r.n(2); }
    let (row, win2, bl) = (r.n(2) == 0, r.n(2) == 0, r.n(4) != 0);
    let f = fleet(row, win2, bl);
    let mut log = format!("seed {seed} row={row} win2={win2} bload={bl}:");
    let mut bad = BTreeSet::new();
    let mut wins = win2;
    let mut unpinned: BTreeSet<&str> = BTreeSet::new();
    let mut closed: BTreeSet<&str> = BTreeSet::new();
    let mut ot = false;
    for _ in 0..3 + r.n(5) {
        let d = r.n(3);
        let url = ALL[r.n(4)];
        let m = &f.m[d];
        let done = match r.n(9) {
            0 => { log += &format!(" load({d},{url})"); load(m, url) }
            1 | 2 | 3 | 4 => { let x = unpin(m, url); if x { unpinned.insert(url); log += &format!(" unpin({d},{url})"); } x }
            5 | 6 => { let x = close(m, url); if x { closed.insert(url); log += &format!(" close({d},{url})"); } x }
            7 => { if !ot { ot = true; f.ot(); log += " OT"; true } else { false } }
            _ => { wins = true; other_window(&f.m[1]); log += " otherwin(1)"; true }
        };
        if !done { continue; }
        let before: Vec<_> = f.m.iter().map(|m| loaded(&m.store.snapshot())).collect();
        if r.n(4) == 0 { log += " nosync"; continue; }
        f.sync(4);
        for (i, m) in f.m.iter().enumerate() {
            let s = m.store.snapshot();
            let now: BTreeSet<String> = s.tabs.values().map(|t| t.url.clone()).collect();
            for u in &before[i] {
                if !now.contains(u) && !closed.contains(u.as_str()) { bad.insert("LOADED PAGE CLOSED".to_owned()); }
            }
            let have = pins(&s);
            for u in ALL { if !unpinned.contains(u) && !closed.contains(u) && !have.contains(u) { bad.insert("PIN LOST".into()); } }
            if keys(&s).values().any(|v| v.len() > 1) { bad.insert("KEY SHARED ON ONE COMPUTER".into()); }
        }
        let mut all: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for m in &f.m { for (k, v) in keys(&m.store.snapshot()) { all.entry(k).or_default().extend(v); } }
        if all.values().any(|v| v.len() > 1) { bad.insert("KEY SHARED BETWEEN COMPUTERS".into()); }
    }
    if !ot { f.ot(); log += " OTend"; }
    f.sync(6);
    let one: Vec<String> = f.m.iter().map(|m| show(&m.store.snapshot())).collect();
    f.sync(4);
    let two: Vec<String> = f.m.iter().map(|m| show(&m.store.snapshot())).collect();
    if one != two { bad.insert("NOT SETTLED AT REST".into()); }
    let most = f.m.iter().map(|m| { let s = m.store.snapshot(); let mut c: BTreeMap<(String, String), usize> = BTreeMap::new(); for t in s.tabs.values().filter(|t| ALL.contains(&t.url.as_str())) { *c.entry((t.window_id.to_string(), t.url.clone())).or_default() += 1; } c.values().copied().max().unwrap_or(0) }).max().unwrap();
    bad.insert(format!("copies of one page in a window: {most}"));
    (bad.into_iter().map(|b| format!("{} / {b}", if wins { "B two windows" } else { "one window" })).collect(), log)
}
#[test]
fn rk_random() {
    let n: u64 = std::env::var("RK_N").ok().and_then(|v| v.parse().ok()).unwrap_or(1500);
    let start = std::time::Instant::now();
    let out: Vec<_> = (1..=n).into_par_iter().filter(|_| start.elapsed().as_secs() < 50).map(run).collect();
    let mut t: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (bad, log) in &out { for b in bad { t.entry(b.clone()).or_default().push(log.clone()); } }
    println!("REV random ran {} in {:?}", out.len(), start.elapsed());
    for (k, mut v) in t { v.sort_by_key(String::len); println!("REV random {} {k}", v.len()); for l in v.iter().take(4) { println!("REV    {k} <- {l}"); } }
}

fn problems(f: &Fleet) -> String {
    let mut out = Vec::new();
    let mut all: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for m in &f.m {
        let k = keys(&m.store.snapshot());
        if k.values().any(|v| v.len() > 1) { out.push(format!("{} shares a key", m.name)); }
        for (a, b) in k { all.entry(a).or_default().extend(b); }
    }
    if all.values().any(|v| v.len() > 1) { out.push("shared between computers".into()); }
    let count = |s: &BrowserState| s.tabs.len() + s.groups.len() + s.persisted.parked_pins.values().map(|x| x.tabs.len()).sum::<usize>();
    let one: Vec<_> = f.m.iter().map(|m| count(&m.store.snapshot())).collect();
    f.sync(5);
    let two: Vec<_> = f.m.iter().map(|m| count(&m.store.snapshot())).collect();
    if one != two { out.push(format!("counts move at rest {one:?} {two:?}")); }
    format!("problems {out:?}")
}
fn pinned_only(f: &Fleet) -> String {
    f.m.iter().map(|m| {
        let s = m.store.snapshot();
        let parked: Vec<String> = s.persisted.parked_pins.values().flat_map(|x| x.tabs.iter().map(|t| format!("{} key {} pin {}", t.snapshot.url, t.id, t.snapshot.pin.is_some() || t.group_id.is_some()))).collect();
        format!("{}: pins {:?} parked {parked:?}", m.name, pins(&s))
    }).collect::<Vec<_>>().join(" || ")
}
#[test]
fn rk_nested() {
    for order in [[DOCS, DOCS2], [DOCS2, DOCS]] {
        for late in [false, true] {
            let f = fleet_of(false, false, true, true);
            if !late { f.ot(); }
            println!("REV nested {order:?} late={late} start {} {}", problems(&f), pinned_only(&f));
            for u in order { unpin(&f.m[if u == DOCS { 0 } else { 2 }], u); f.sync(4); }
            if late { f.ot(); }
            println!("REV nested {order:?} late={late} end {} {}", problems(&f), pinned_only(&f));
        }
    }
}
#[test]
fn rk_parked_and_other_profile() {
    for order in [vec![MAIL], vec![MAIL, REN], vec![REN, MAIL], vec![MAIL, REN, DOCS, DOCS2]] {
        let f = fleet(false, false, true);
        let b = &f.m[1];
        let other = super::rebase_tests::create_profile(&b.store, "Other");
        let mine: Vec<_> = crate::adapters::pinned::main_windows(&b.store.snapshot()).iter().map(|w| w.id.clone()).collect();
        open_win(&b.store, &other, Some("https://other.example/"));
        for window in mine { b.store.dispatch(Action::CloseWindow { window }).unwrap(); }
        f.sync(3);
        println!("REV parked {order:?} start {} {}", problems(&f), pinned_only(&f));
        for u in &order { unpin(&f.m[if *u == MAIL || *u == DOCS { 0 } else { 2 }], u); f.sync(4); }
        println!("REV parked {order:?} unpinned {} {}", problems(&f), pinned_only(&f));
        open_win(&b.store, &p(), None);
        f.sync(4);
        println!("REV parked {order:?} window back {} {}", problems(&f), pinned_only(&f));
    }
}
