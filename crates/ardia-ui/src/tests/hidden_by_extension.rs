use ardia_state::commands::Command;
use ardia_state::{Action, PageUpdate, TabId};
use gpui::TestAppContext;

use super::support::Browser;
use crate::host::UiHost;
use crate::mock::HostCall;

fn hide(browser: &Browser, cx: &mut TestAppContext, tab: &TabId) {
    browser.act(
        cx,
        Action::UpdatePage {
            tab: tab.clone(),
            update: PageUpdate {
                hidden_by_extension: Some(true),
                ..PageUpdate::default()
            },
        },
    );
}

fn run(browser: &Browser, cx: &mut TestAppContext, id: &str) {
    browser
        .handle
        .update(cx, |view, window, cx| view.run_command(id, window, cx))
        .expect("the window is open");
    cx.run_until_parked();
}

fn shown_on_request(browser: &Browser) -> Vec<Vec<TabId>> {
    browser
        .host
        .take_calls()
        .into_iter()
        .filter_map(|call| match call {
            HostCall::ShowHiddenTabs(tabs) => Some(tabs),
            _ => None,
        })
        .collect()
}

fn hidden_tabs_row(browser: &Browser) -> Option<String> {
    let state = browser.state();
    crate::omnibox::window_actions(
        &state,
        Some(browser.window.as_str()),
        browser.host.shows_hidden_tabs(),
    )
    .into_iter()
    .find(|row| row.id == Command::ShowHiddenTabs.id())
    .map(|row| row.title)
}

#[gpui::test]
fn show_hidden_tabs_asks_the_host_to_show_every_hidden_tab_in_the_window(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let a = browser.new_tab(cx, "https://a.example/");
    browser.new_tab(cx, "https://b.example/");
    let c = browser.new_tab(cx, "https://c.example/");
    browser.host.take_calls();
    run(&browser, cx, Command::ShowHiddenTabs.id());
    assert!(shown_on_request(&browser).is_empty(), "nothing hidden");
    hide(&browser, cx, &a);
    hide(&browser, cx, &c);
    run(&browser, cx, Command::ShowHiddenTabs.id());
    assert_eq!(shown_on_request(&browser), vec![vec![a, c]]);
}

#[gpui::test]
fn the_command_bar_offers_show_hidden_tabs_with_a_count_only_while_tabs_are_hidden(
    cx: &mut TestAppContext,
) {
    let browser = Browser::open(cx);
    let a = browser.new_tab(cx, "https://a.example/");
    let b = browser.new_tab(cx, "https://b.example/");
    browser.new_tab(cx, "https://c.example/");
    assert_eq!(hidden_tabs_row(&browser), None);
    hide(&browser, cx, &a);
    hide(&browser, cx, &b);
    assert_eq!(
        hidden_tabs_row(&browser).as_deref(),
        Some("Show Hidden Tabs (2)")
    );
    let mut catalog_only = crate::omnibox::base_actions(false);
    catalog_only.extend(crate::omnibox::window_actions(&browser.state(), None, true));
    assert!(
        !catalog_only
            .iter()
            .any(|row| row.id == Command::ShowHiddenTabs.id())
    );
}

#[gpui::test]
fn a_host_that_cannot_show_hidden_tabs_never_offers_or_runs_show_hidden_tabs(
    cx: &mut TestAppContext,
) {
    let browser = Browser::open(cx);
    browser.host.set_shows_hidden_tabs(false);
    let a = browser.new_tab(cx, "https://a.example/");
    browser.new_tab(cx, "https://b.example/");
    hide(&browser, cx, &a);
    assert_eq!(hidden_tabs_row(&browser), None);
    browser.host.take_calls();
    run(&browser, cx, Command::ShowHiddenTabs.id());
    assert!(shown_on_request(&browser).is_empty());
}

#[gpui::test]
fn window_titles_count_only_listed_tabs(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let a = browser.new_tab(cx, "https://a.example/");
    browser.new_tab(cx, "https://b.example/");
    let title = |browser: &Browser| {
        let state = browser.state();
        let window = state.window(browser.window.as_str()).expect("the window");
        crate::popovers::menu_items::window_title(&state, window)
    };
    assert!(title(&browser).ends_with("& 2 Tabs"), "{}", title(&browser));
    hide(&browser, cx, &a);
    assert!(title(&browser).ends_with("& 1 Tab"), "{}", title(&browser));
}

#[gpui::test]
fn move_tab_down_steps_over_a_hidden_neighbour(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    let a = browser.new_tab(cx, "https://a.example/");
    let b = browser.new_tab(cx, "https://b.example/");
    let c = browser.new_tab(cx, "https://c.example/");
    browser.act(cx, Action::ActivateTab { tab: a.clone() });
    hide(&browser, cx, &b);
    run(&browser, cx, Command::MoveTabDown.id());
    let order = browser.state().windows[&browser.window].tab_ids.clone();
    let at = |id: &TabId| order.iter().position(|t| t == id).expect("listed");
    assert!(at(&a) > at(&c), "a moved past c: {order:?}");
}

#[gpui::test]
fn the_open_command_bar_offers_show_hidden_tabs_for_a_tab_hidden_after_it_opened(
    cx: &mut TestAppContext,
) {
    let browser = Browser::open(cx);
    let a = browser.new_tab(cx, "https://a.example/");
    let b = browser.new_tab(cx, "https://b.example/");
    browser.new_tab(cx, "https://c.example/");
    browser.keys(cx, "cmd-l");
    hide(&browser, cx, &a);
    browser.typed(cx, "show hidden");
    let offered = |browser: &Browser, cx: &mut TestAppContext| {
        browser.view(cx, |view| {
            assert!(view.panel.is_open(), "the bar stays open");
            view.panel.result.items.iter().find_map(|item| match item {
                ardia_state::omnibox::Suggestion::Action { id, title, .. }
                    if id == Command::ShowHiddenTabs.id() =>
                {
                    Some(title.clone())
                }
                _ => None,
            })
        })
    };
    assert_eq!(
        offered(&browser, cx).as_deref(),
        Some("Show Hidden Tabs (1)")
    );
    hide(&browser, cx, &b);
    browser.keys(cx, "backspace");
    assert_eq!(
        offered(&browser, cx).as_deref(),
        Some("Show Hidden Tabs (2)")
    );
}

fn hide_by(browser: &Browser, cx: &mut TestAppContext, tab: &TabId, extension: &str) {
    browser.act(
        cx,
        Action::UpdatePage {
            tab: tab.clone(),
            update: PageUpdate {
                hidden_by_extension: Some(true),
                hiding_extension: Some(extension.to_owned()),
                ..PageUpdate::default()
            },
        },
    );
}

fn with_extension(browser: &Browser, id: &str, name: &str) {
    browser
        .host
        .set_extensions(vec![crate::host_data::ExtensionItem {
            id: id.to_owned(),
            name: name.to_owned(),
            enabled: true,
            ..Default::default()
        }]);
}

fn notices(browser: &Browser) -> Vec<ardia_state::windows::Toast> {
    browser
        .state()
        .window(browser.window.as_str())
        .map(|window| {
            window
                .chrome
                .toasts
                .iter()
                .filter(|toast| {
                    toast
                        .action
                        .as_deref()
                        .is_some_and(crate::popovers::hidden_tabs_notice::is_notice)
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

fn press(
    browser: &Browser,
    cx: &mut TestAppContext,
    toast: &ardia_state::windows::Toast,
    title: &str,
) {
    let action = toast.action.clone().expect("the notice has buttons");
    let command = crate::popovers::toast::toast_buttons(&action)
        .into_iter()
        .find(|(shown, _)| *shown == title)
        .map(|(_, command)| command)
        .unwrap_or_else(|| panic!("the notice offers {title}"));
    browser
        .handle
        .update(cx, |view, window, cx| {
            view.handle(
                crate::msg::Msg::ToastAction {
                    id: toast.id,
                    command: command.into(),
                },
                window,
                cx,
            )
        })
        .expect("the window is open");
    cx.run_until_parked();
}

fn notice_record(
    browser: &Browser,
    extension: &str,
) -> Option<ardia_state::profiles::HiddenTabsNotice> {
    let state = browser.state();
    let window = state.window(browser.window.as_str()).expect("the window");
    state
        .profile(window.profile_id.as_str())
        .and_then(|profile| profile.hidden_tabs_notice(extension))
}

#[gpui::test]
fn the_notice_appears_on_an_extensions_first_hide_and_not_again_after_keep_or_a_restart(
    cx: &mut TestAppContext,
) {
    use crate::popovers::hidden_tabs_notice::KEEP_TITLE;
    use ardia_state::profiles::HiddenTabsNotice;
    let browser = Browser::open(cx);
    with_extension(&browser, "stg", "Simple Tab Groups");
    let a = browser.new_tab(cx, "https://a.example/");
    let b = browser.new_tab(cx, "https://b.example/");
    let c = browser.new_tab(cx, "https://c.example/");
    browser.new_tab(cx, "https://d.example/");
    assert!(notices(&browser).is_empty());
    hide_by(&browser, cx, &a, "stg");
    let shown = notices(&browser);
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert_eq!(
        shown[0].message,
        crate::popovers::hidden_tabs_notice::message(Some("Simple Tab Groups"))
    );
    assert_eq!(shown[0].expires_at, None, "it waits for an answer");
    assert_eq!(
        notice_record(&browser, "stg"),
        Some(HiddenTabsNotice::Shown)
    );
    hide_by(&browser, cx, &b, "stg");
    assert_eq!(notices(&browser).len(), 1, "one notice per extension");
    press(&browser, cx, &shown[0], KEEP_TITLE);
    assert!(notices(&browser).is_empty(), "Keep closes it");
    assert_eq!(notice_record(&browser, "stg"), Some(HiddenTabsNotice::Kept));
    hide_by(&browser, cx, &c, "stg");
    assert!(notices(&browser).is_empty(), "kept stays quiet");

    let browser = browser.reopened(cx);
    with_extension(&browser, "stg", "Simple Tab Groups");
    assert_eq!(notice_record(&browser, "stg"), Some(HiddenTabsNotice::Kept));
    let d = browser.new_tab(cx, "https://e.example/");
    hide_by(&browser, cx, &d, "stg");
    assert!(notices(&browser).is_empty(), "kept across a restart");
    let e = browser.new_tab(cx, "https://f.example/");
    browser.new_tab(cx, "https://g.example/");
    hide_by(&browser, cx, &e, "another");
    assert_eq!(
        notices(&browser).len(),
        1,
        "another extension gets its own notice"
    );
}

#[gpui::test]
fn disable_extension_asks_the_host_to_turn_that_extension_off(cx: &mut TestAppContext) {
    use crate::popovers::hidden_tabs_notice::DISABLE_TITLE;
    use crate::settings::data::SettingsCall;
    let browser = Browser::open(cx);
    with_extension(&browser, "stg", "Simple Tab Groups");
    let a = browser.new_tab(cx, "https://a.example/");
    browser.new_tab(cx, "https://b.example/");
    hide_by(&browser, cx, &a, "stg");
    let shown = notices(&browser);
    assert_eq!(shown.len(), 1);
    press(&browser, cx, &shown[0], DISABLE_TITLE);
    let profile = browser.state().windows[&browser.window].profile_id.clone();
    assert_eq!(
        browser.host.settings_calls(),
        vec![SettingsCall::SetExtensionEnabled {
            profile,
            id: "stg".into(),
            enabled: false,
        }]
    );
    assert!(notices(&browser).is_empty());
}

#[gpui::test]
fn no_notice_appears_when_the_host_cannot_show_hidden_tabs(cx: &mut TestAppContext) {
    let browser = Browser::open(cx);
    browser.host.set_shows_hidden_tabs(false);
    with_extension(&browser, "stg", "Simple Tab Groups");
    let a = browser.new_tab(cx, "https://a.example/");
    browser.new_tab(cx, "https://b.example/");
    hide_by(&browser, cx, &a, "stg");
    assert!(notices(&browser).is_empty());
    assert_eq!(notice_record(&browser, "stg"), None);
}

fn open_sidebar_menu(browser: &Browser, cx: &mut TestAppContext) {
    browser
        .handle
        .update(cx, |view, window, cx| {
            view.handle(
                crate::msg::Msg::Menu(Some((
                    crate::msg::MenuTarget::NewTab,
                    gpui::point(gpui::px(60.), gpui::px(200.)),
                ))),
                window,
                cx,
            )
        })
        .expect("the window is open");
    browser.redraw(cx);
}

fn hidden_list(browser: &Browser, shows: bool) -> Option<(String, Vec<String>)> {
    use crate::popovers::context_menu::MenuEntry;
    let state = browser.state();
    let window = state.window(browser.window.as_str()).expect("the window");
    match crate::popovers::menu_items::hidden_tabs_menu(
        &state,
        window,
        shows,
        crate::primitives::favicon::tab_favicon_of,
    )? {
        MenuEntry::Submenu(sub) => Some((
            sub.title.to_string(),
            sub.children
                .iter()
                .map(|child| match child {
                    MenuEntry::Item(item) => item.key.to_string(),
                    other => panic!("{other:?}"),
                })
                .collect(),
        )),
        other => panic!("{other:?}"),
    }
}

#[gpui::test]
fn the_hidden_tabs_list_appears_only_with_hidden_tabs_and_lists_them_in_order(
    cx: &mut TestAppContext,
) {
    use crate::popovers::menu_items::hidden_tab_key;
    let browser = Browser::open(cx);
    let a = browser.new_tab(cx, "https://a.example/");
    browser.new_tab(cx, "https://b.example/");
    let c = browser.new_tab(cx, "https://c.example/");
    assert_eq!(hidden_list(&browser, true), None);
    open_sidebar_menu(&browser, cx);
    assert!(
        browser.bounds(cx, "menu-newTab").is_some(),
        "the menu is open"
    );
    assert!(browser.bounds(cx, "menu-hiddenTabs").is_none());
    browser
        .handle
        .update(cx, |view, window, cx| {
            view.handle(crate::msg::Msg::Menu(None), window, cx)
        })
        .expect("the window is open");
    hide(&browser, cx, &c);
    hide(&browser, cx, &a);
    assert_eq!(
        hidden_list(&browser, true),
        Some((
            "Hidden Tabs (2)".to_owned(),
            vec![hidden_tab_key(&a), hidden_tab_key(&c)]
        ))
    );
    assert_eq!(hidden_list(&browser, false), None);
    open_sidebar_menu(&browser, cx);
    assert!(browser.bounds(cx, "menu-hiddenTabs").is_some());
}

#[gpui::test]
fn picking_a_hidden_tab_from_the_list_shows_and_selects_it(cx: &mut TestAppContext) {
    use crate::popovers::menu_items::hidden_tab_key;
    let browser = Browser::open(cx);
    let a = browser.new_tab(cx, "https://a.example/");
    browser.new_tab(cx, "https://b.example/");
    let c = browser.new_tab(cx, "https://c.example/");
    hide(&browser, cx, &a);
    hide(&browser, cx, &c);
    browser.host.take_calls();
    open_sidebar_menu(&browser, cx);
    browser.click(cx, "menu-hiddenTabs");
    let row: &'static str = Box::leak(format!("menu-{}", hidden_tab_key(&a)).into_boxed_str());
    browser.click(cx, row);
    assert_eq!(shown_on_request(&browser), vec![vec![a.clone()]]);
    assert_eq!(browser.active(), a);
    assert!(
        browser.bounds(cx, "context-menu").is_none(),
        "the menu closes"
    );
}
