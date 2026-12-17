use gpui::{AnyElement, prelude::*};

use super::{
    Bar, TrailingItems, ink_for, items_fitting, items_width, minimum_slots, trailing_items,
    trailing_row,
};
use crate::window::chrome::Chrome;
use ardia_state::settings::AddressBarButtons;
use ardia_theme::layout::toolbar;

pub fn sidebar_field_row() -> toolbar::ToolbarRow {
    let radius = crate::sidebar::row_look::concentric(
        crate::sidebar::row_look::chrome_radius(),
        crate::sidebar::FIELD_CONTROL_INSET,
    );
    toolbar::ToolbarRow {
        button_radius: radius,
        field_button: crate::sidebar::FIELD_CONTROL_BOX,
        field_button_radius: radius,
        extension_button: crate::sidebar::FIELD_CONTROL_BOX,
        item_gap: ardia_theme::tokens::space::XXS,
        ..toolbar::REGULAR
    }
}

pub fn sidebar_field_extensions_shown(c: &Chrome, hovered: bool) -> bool {
    c.state.settings.address_bar_buttons == AddressBarButtons::Always
        || hovered
        || c.host.extension_popup(&c.window.id).is_some()
        || crate::content::toolbar_extensions::drag_of(&c.window.id).is_some()
}

pub(crate) fn sidebar_field_items(
    row: &toolbar::ToolbarRow,
    room: f32,
    casting: bool,
    actions: usize,
    menu: bool,
) -> TrailingItems {
    let needed = minimum_slots(casting, actions).max(usize::from(casting) + usize::from(menu));
    let slots = items_fitting(row, room).max(needed);
    let items = trailing_items(casting, actions, slots);
    if !menu || items.overflow || items.count() >= slots {
        return items;
    }
    TrailingItems {
        overflow: true,
        ..items
    }
}

pub fn sidebar_field_has_accessories(c: &Chrome, menu: bool) -> bool {
    let Some(tab) = c.active else {
        return false;
    };
    let feed = crate::content::toolbar_extensions::feed_from_host(
        c.host.as_ref(),
        &c.window.id,
        Some(&tab.id),
    );
    menu || feed.casting.contains(&tab.id) || !feed.actions_of(&c.window.profile_id).is_empty()
}

pub fn sidebar_field_accessories(
    c: &Chrome,
    shown: bool,
    room: impl FnOnce(f32) -> f32,
    pressed: Option<&'static str>,
    menu: bool,
) -> Option<AnyElement> {
    let tab = c.active.filter(|_| shown);
    let feed = tab.map(|tab| {
        crate::content::toolbar_extensions::feed_from_host(
            c.host.as_ref(),
            &c.window.id,
            Some(&tab.id),
        )
    });
    let actions = feed
        .as_ref()
        .map_or(&[][..], |feed| feed.actions_of(&c.window.profile_id));
    let casting = feed
        .as_ref()
        .zip(tab)
        .is_some_and(|(feed, tab)| feed.casting.contains(&tab.id));
    let row = &sidebar_field_row();
    let room = room(items_width(row, actions.len() + usize::from(casting)));
    let items = sidebar_field_items(row, room, casting, actions.len(), menu);
    tab.filter(|_| items.count() > 0).map(|tab| {
        let bar = Bar {
            c,
            ink: ink_for(c, None),
            row,
            pressed,
        };
        trailing_row(&bar, tab, actions, items, "sidebar-field-extensions")
            .flex_none()
            .into_any_element()
    })
}
