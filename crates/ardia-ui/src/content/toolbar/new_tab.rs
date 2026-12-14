use super::{
    FIELD_MIN_WIDTH, TrailingItems, is_new_tab_page, minimum_slots, shows_incognito_badge,
    trailing_items,
};
use crate::sidebar::EmptyFieldButtons;
use crate::window::chrome::Chrome;
use ardia_state::tabs::Tab;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NewTabTrail {
    pub menus: EmptyFieldButtons,
    pub incognito_cue: bool,
}

impl NewTabTrail {
    pub fn shown(self) -> bool {
        self.menus != EmptyFieldButtons::default()
    }

    pub(super) fn field_floor(self) -> f32 {
        if self.incognito_cue {
            FIELD_MIN_WIDTH
        } else {
            0.0
        }
    }
}

pub(super) fn new_tab_items(
    casting: bool,
    actions: usize,
    slots: usize,
    menus: EmptyFieldButtons,
) -> TrailingItems {
    if !menus.extensions || slots <= minimum_slots(casting, actions) {
        let items = trailing_items(casting, actions, slots);
        let bookmarks = menus.bookmarks && slots > items.count();
        return TrailingItems { bookmarks, ..items };
    }
    let shown = actions.min(slots - usize::from(casting) - 1);
    TrailingItems {
        bookmarks: menus.bookmarks && slots > usize::from(casting) + shown + 1,
        cast: casting,
        actions: shown,
        overflow: true,
    }
}

pub fn new_tab_trail(
    c: &Chrome,
    tab: Option<&Tab>,
    in_split: bool,
    owns_incognito: bool,
) -> NewTabTrail {
    if in_split || tab.is_none() || !is_new_tab_page(tab) || c.shows_extension_new_tab_page(tab) {
        return NewTabTrail::default();
    }
    NewTabTrail {
        menus: crate::sidebar::empty_field_buttons(
            ardia_state::shortcuts::Platform::current(),
            c.state.settings.show_bookmarks,
        ),
        incognito_cue: shows_incognito_badge(c, owns_incognito),
    }
}
