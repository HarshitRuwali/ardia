use super::*;

pub fn sidebar_menu(state: &BrowserState, window: &BrowserWindow) -> Vec<MenuEntry> {
    sidebar_menu_with(state, window, false, None)
}

pub const HIDDEN_TABS_MENU: &str = "hiddenTabs";
pub const HIDDEN_TAB_PICKS: &str = "hidden_tabs_list_picks";

pub fn hidden_tab_key(tab: &TabId) -> String {
    format!("hiddenTab:{tab}")
}

pub fn hidden_tabs_menu(
    state: &BrowserState,
    window: &BrowserWindow,
    shows_hidden_tabs: bool,
    favicon: impl Fn(&ardia_state::tabs::Tab) -> crate::primitives::favicon::Favicon,
) -> Option<MenuEntry> {
    if !shows_hidden_tabs {
        return None;
    }
    let items: Vec<MenuEntry> = state
        .hidden_tabs_in(window.id.as_str())
        .iter()
        .filter_map(|id| state.tab(id.as_str()))
        .map(|tab| {
            MenuItem::new(
                hidden_tab_key(&tab.id),
                crate::window::chrome::display_title(tab),
            )
            .verbatim()
            .favicon(favicon(tab))
            .msg(Msg::Count(HIDDEN_TAB_PICKS))
            .msg(Msg::ShowHiddenTab(tab.id.clone()))
            .msg(Msg::SwitchToTab(tab.id.clone()))
            .entry()
        })
        .collect();
    (!items.is_empty()).then(|| {
        let title = format!("{} ({})", crate::i18n::t("Hidden Tabs"), items.len());
        MenuEntry::submenu(HIDDEN_TABS_MENU, title, Some(Icon::EyeSlash), items).verbatim()
    })
}

pub fn sidebar_menu_with(
    state: &BrowserState,
    window: &BrowserWindow,
    can_add_shared: bool,
    hidden_tabs: Option<MenuEntry>,
) -> Vec<MenuEntry> {
    let active = state.active_tab(window.id.as_str()).is_some();
    sections(vec![
        vec![
            MenuItem::new("newTab", "New Tab")
                .icon(Icon::Plus)
                .shortcut(hint(state, "newTab"))
                .msg(Msg::command("newTab"))
                .entry(),
            MenuItem::new("newTabInSplit", "New Tab in Split View")
                .icon(Icon::Split)
                .enabled(active)
                .shortcut(hint(state, "openSplitPane"))
                .msg(store(Action::OpenSplitPane {
                    window: window.id.clone(),
                    side: SplitSide::Right,
                    url: None,
                }))
                .entry(),
            MenuItem::new("reopen", "Reopen Closed Tab")
                .icon(Icon::History)
                .enabled(state.newest_closed(Some(&window.id)).is_some())
                .shortcut(hint(state, "reopenClosedTab"))
                .msg(store(Action::ReopenClosed {
                    window: Some(window.id.clone()),
                }))
                .entry(),
        ]
        .into_iter()
        .chain(hidden_tabs)
        .collect(),
        new_tab_container_entries(state, &window.id, &window.profile_id),
        vec![
            MenuItem::new("newGroup", "New Group")
                .icon(Icon::Folder)
                .msg(store(Action::NewTab {
                    window: window.id.clone(),
                    tab: NewTab::default(),
                }))
                .msg(store(Action::SelectTabs {
                    window: window.id.clone(),
                    tabs: Vec::new(),
                }))
                .msg(Msg::command("newGroupWithTabs"))
                .entry(),
        ]
        .into_iter()
        .chain((window.kind != WindowKind::Incognito).then(|| {
            MenuEntry::submenu(
                "newLiveFolder",
                "New Live Folder",
                Some(Icon::Split),
                vec![
                    MenuItem::new("newLiveFolder:pullRequests", "Pull Requests")
                        .icon(Icon::Split)
                        .msg(Msg::Live(LiveCommand::CreateFolder {
                            window: window.id.clone(),
                            kind: LiveFolderKind::PullRequests,
                            sources: None,
                            name: None,
                        }))
                        .entry(),
                    MenuItem::new("newLiveFolder:documents", "Documents")
                        .icon(Icon::Doc)
                        .msg(Msg::Live(LiveCommand::CreateFolder {
                            window: window.id.clone(),
                            kind: LiveFolderKind::Documents,
                            sources: None,
                            name: None,
                        }))
                        .entry(),
                ],
            )
        }))
        .chain(can_add_shared.then(|| {
            MenuItem::new("addShared", "Add Shared Folder…")
                .icon(Icon::PersonTwo)
                .msg(Msg::command(ADD_SHARED_FOLDER))
                .entry()
        }))
        .chain([crate::sidebar::sort_tabs::sort_menu(
            state,
            &crate::sidebar::sort_tabs::SortTarget::window(&window.id),
            true,
        )])
        .collect(),
        vec![MenuEntry::submenu(
            "browserLayout",
            "Browser Layout",
            Some(Icon::SidebarLeft),
            browser_layout_items(state, window),
        )],
        vec![
            {
                let duplicates = crate::sidebar::overflow_menu::duplicate_tabs(state, window);
                let mut item = MenuItem::new("closeDuplicates", "Close Duplicate Tabs")
                    .shortcut(hint(state, "closeDuplicateTabs"))
                    .enabled(!duplicates.is_empty());
                if !duplicates.is_empty() {
                    item = item.msg(Msg::command("closeDuplicateTabs"));
                }
                item.entry()
            },
            MenuItem::new("closeAll", "Close All Tabs")
                .icon(Icon::XMark)
                .shortcut(hint(state, "closeAllTabs"))
                .msg(Msg::command("closeAllTabs"))
                .entry(),
        ],
    ])
}
