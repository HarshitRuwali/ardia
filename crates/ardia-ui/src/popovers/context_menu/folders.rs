use super::*;

pub fn tile_folder_menu(c: &Chrome, folder: &str) -> Vec<MenuEntry> {
    let active = c.window.active_tab();
    let mut entries: Vec<MenuEntry> = crate::sidebar::tab_strip::folder_members(c, folder)
        .iter()
        .map(|tab| {
            MenuItem::new(
                SharedString::from(format!("tile-folder-tab:{}", tab.id)),
                crate::window::chrome::tab_title(tab),
            )
            .verbatim()
            .checked(active == Some(&tab.id))
            .msg(Msg::Store(ardia_state::Action::ActivateTab {
                tab: tab.id.clone(),
            }))
            .entry()
        })
        .collect();
    entries.push(MenuEntry::Separator);
    entries.push(rename_folder_item(folder));
    entries
}

pub fn strip_folder_menu(
    state: &ardia_state::BrowserState,
    window: &str,
    group: &ardia_state::GroupId,
) -> Vec<MenuEntry> {
    let active = state.active_tab(window).map(|t| t.id.clone());
    folder_entries(state, group, active.as_ref())
}

fn folder_entries(
    state: &ardia_state::BrowserState,
    group: &ardia_state::GroupId,
    active: Option<&ardia_state::TabId>,
) -> Vec<MenuEntry> {
    let Some(g) = state.group(group.as_str()) else {
        return Vec::new();
    };
    let children: Vec<&std::sync::Arc<ardia_state::groups::TabGroup>> = state
        .groups
        .values()
        .filter(|c| c.parent_id.as_ref() == Some(group))
        .collect();
    let mut listed: Vec<String> = Vec::new();
    let mut entries: Vec<MenuEntry> = Vec::new();
    for id in &g.tab_ids {
        if let Some(child) = children.iter().find(|c| c.tab_ids.contains(id)) {
            let key = format!("group:{}", child.id);
            if !listed.contains(&key) {
                listed.push(key);
                entries.push(
                    MenuEntry::submenu(
                        SharedString::from(format!("strip-folder-group:{}", child.id)),
                        group_label(state, child),
                        Some(Icon::Folder),
                        folder_entries(state, &child.id, active),
                    )
                    .verbatim()
                    .symbol("folder"),
                );
            }
            continue;
        }
        let tabs = match state.split_of(id.as_str()) {
            Some(split) => {
                let key = format!("split:{}", split.id);
                if listed.contains(&key) {
                    continue;
                }
                listed.push(key);
                split.tab_ids()
            }
            None => vec![id.clone()],
        };
        for tab in tabs
            .iter()
            .filter_map(|t| state.tab(t.as_str()))
            .filter(|t| t.listed())
        {
            entries.push(
                MenuItem::new(
                    SharedString::from(format!("strip-folder-tab:{}", tab.id)),
                    crate::window::chrome::tab_title(tab),
                )
                .verbatim()
                .checked(active == Some(&tab.id))
                .msg(Msg::Store(ardia_state::Action::ActivateTab {
                    tab: tab.id.clone(),
                }))
                .entry(),
            );
        }
    }
    entries
}

fn group_label(state: &ardia_state::BrowserState, g: &ardia_state::groups::TabGroup) -> String {
    if g.name.is_empty() {
        let n = state.listed_tab_count(&g.tab_ids);
        format!("{n} {}", if n == 1 { "Tab" } else { "Tabs" })
    } else {
        g.name.clone()
    }
}

fn rename_folder_item(folder: &str) -> MenuEntry {
    MenuItem::new("tile-folder-rename", "Rename\u{2026}")
        .symbol("pencil")
        .msg(Msg::RenameTileFolder(folder.to_owned()))
        .entry()
}

pub fn tile_folder_actions(c: &Chrome, folder: &str) -> Vec<MenuEntry> {
    let members: Vec<ardia_state::TabId> = crate::sidebar::tab_strip::folder_members(c, folder)
        .iter()
        .map(|t| t.id.clone())
        .collect();
    let count = members.len();
    let unpin = Msg::Stores(
        members
            .iter()
            .map(|tab| ardia_state::Action::SetPin {
                tab: tab.clone(),
                pin: None,
            })
            .collect(),
    );
    vec![
        rename_folder_item(folder),
        MenuEntry::Separator,
        MenuItem::new(
            "tile-folder-unpin",
            format!("Unpin {count} {}", if count == 1 { "Tab" } else { "Tabs" }),
        )
        .symbol("pin.slash")
        .msg(unpin)
        .entry(),
        MenuItem::new("tile-folder-remove", "Remove Folder")
            .symbol("folder.badge.minus")
            .msg(Msg::Stores(
                members
                    .iter()
                    .map(|tab| ardia_state::Action::SetPin {
                        tab: tab.clone(),
                        pin: Some(ardia_state::model::TabPin::TILE),
                    })
                    .collect(),
            ))
            .entry(),
    ]
}
