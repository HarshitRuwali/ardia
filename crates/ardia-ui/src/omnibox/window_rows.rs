use super::*;

pub(crate) fn window_actions(
    state: &BrowserState,
    window: Option<&str>,
    shows_hidden_tabs: bool,
) -> Vec<CommandAction> {
    let Some(window) = window.filter(|w| state.window(w).is_some()) else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    if ardia_state::duplicate_tabs::has_duplicate_tabs(state, window) {
        let id = Command::CloseDuplicateTabs.id();
        rows.push(CommandAction {
            id: id.to_owned(),
            title: Command::CloseDuplicateTabs.spec().command_bar_title(None),
            keywords: keyword_strings(id),
            hint: None,
            icon: spec_symbol(Command::CloseDuplicateTabs, None),
        });
    }
    rows.extend(hidden_tabs::show_hidden_tabs_action(
        state,
        window,
        shows_hidden_tabs,
    ));
    if ardia_state::tidy::can_tidy_pins(state, window) {
        let id = Command::TidyPins.id();
        rows.push(CommandAction {
            id: id.to_owned(),
            title: Command::TidyPins.spec().command_bar_title(None),
            keywords: keyword_strings(id),
            hint: None,
            icon: spec_symbol(Command::TidyPins, None),
        });
    }
    let target = crate::sidebar::sort_tabs::SortTarget::window(&ardia_state::WindowId::new(window));
    if crate::sidebar::sort_tabs::sortable_count(state, &target) >= 2 {
        let spec = Command::SortTabs.spec();
        for variant in spec.variants {
            let id = format!("{}:{}", Command::SortTabs.id(), variant.arg);
            rows.push(CommandAction {
                title: spec.command_bar_title(Some(variant.arg)),
                hint: None,
                icon: spec_symbol(Command::SortTabs, Some(variant.arg)),
                keywords: keyword_strings(&id),
                id,
            });
        }
    }
    rows.extend(mute_actions(state, window));
    rows
}

fn mute_actions(state: &BrowserState, window: &str) -> Vec<CommandAction> {
    let tab = state.shown_page(window);
    let Some(tab) = tab else {
        return Vec::new();
    };
    let mute = ardia_state::mute::mute_state(state, tab);
    let id = Command::ToggleMute.id();
    let site_id = format!("{id}:site");
    vec![
        CommandAction {
            id: id.to_owned(),
            title: ardia_state::mute::mute_title(mute).to_owned(),
            keywords: keyword_strings(id),
            hint: None,
            icon: spec_symbol(Command::ToggleMute, None),
        },
        CommandAction {
            title: ardia_state::mute::site_mute_title(mute).to_owned(),
            keywords: keyword_strings(&site_id),
            hint: None,
            icon: spec_symbol(Command::ToggleMute, Some("site")),
            id: site_id,
        },
    ]
}
