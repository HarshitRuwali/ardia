use super::{TrailingItems, is_new_tab_page, minimum_slots, trailing_items};
use crate::sidebar::EmptyFieldButtons;
use crate::window::chrome::Chrome;
use ardia_state::tabs::Tab;

pub(super) fn new_tab_items(
    casting: bool,
    actions: usize,
    slots: usize,
    menus: EmptyFieldButtons,
) -> TrailingItems {
    let pinned = minimum_slots(casting, actions);
    let menu = menus.extensions && slots > pinned;
    let bookmarks = menus.bookmarks && slots > pinned + usize::from(menu);
    let rest = slots - usize::from(bookmarks);
    let items = if menu {
        TrailingItems {
            bookmarks: false,
            cast: casting,
            actions: actions.min(rest - usize::from(casting) - 1),
            overflow: true,
        }
    } else {
        trailing_items(casting, actions, rest)
    };
    TrailingItems { bookmarks, ..items }
}

pub fn new_tab_menus(c: &Chrome, tab: Option<&Tab>, in_split: bool) -> EmptyFieldButtons {
    if in_split || tab.is_none() || !is_new_tab_page(tab) || c.shows_extension_new_tab_page(tab) {
        return EmptyFieldButtons::default();
    }
    crate::sidebar::empty_field_buttons(
        ardia_state::shortcuts::Platform::current(),
        c.state.settings.show_bookmarks,
    )
}
