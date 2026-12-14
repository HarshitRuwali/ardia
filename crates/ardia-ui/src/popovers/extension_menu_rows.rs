use std::sync::Arc;

use ardia_engine::{ExtensionMenuButton, ExtensionMenuItem};
use ardia_state::TabId;
use gpui::{App, ClickEvent, Pixels, Point, SharedString, Window};

use crate::host::{HostCommand, TabMenuExtensions, UiHost};
use crate::msg::{Emit, MenuTarget, Msg};
use crate::popovers::context_menu::{MenuEntry, MenuItem};
use crate::popovers::tab_menu_extras::{answers_every_button, clicked_with};
use crate::primitives::controls::{CheckMark, MenuRow};
use crate::window::chrome::Chrome;

impl MenuItem {
    pub fn icon_uri(mut self, uri: Option<impl Into<SharedString>>) -> Self {
        self.icon_uri = uri.map(Into::into);
        self
    }

    pub fn check_mark(mut self, mark: CheckMark) -> Self {
        self.check_mark = mark;
        self
    }
}

impl MenuEntry {
    pub fn icon_uri(self, uri: Option<impl Into<SharedString>>) -> MenuEntry {
        match self {
            MenuEntry::Item(item) => MenuEntry::Item(item.icon_uri(uri)),
            MenuEntry::Submenu(mut sub) => {
                sub.icon_uri = uri.map(Into::into);
                MenuEntry::Submenu(sub)
            }
            other => other,
        }
    }
}

pub fn shown_extension_items(
    host: &Arc<dyn UiHost>,
    tab: &TabId,
) -> Option<Arc<Vec<ExtensionMenuItem>>> {
    match host.tab_menu_extensions(tab) {
        TabMenuExtensions::Items(items) => Some(items),
        _ => None,
    }
}

pub fn ask_for_extension_items(host: &Arc<dyn UiHost>, menu: &Option<(MenuTarget, Point<Pixels>)>) {
    if let Some((MenuTarget::Tab(tab), _)) = menu {
        host.send(HostCommand::OpenTabMenuExtensions(tab.clone()));
    }
}

pub fn waits_for_host(c: &Chrome, target: &MenuTarget) -> bool {
    match target {
        MenuTarget::Tab(tab) => c.host.tab_menu_extensions(tab) == TabMenuExtensions::Waiting,
        _ => false,
    }
}

pub fn with_icon_uri(row: MenuRow, uri: Option<&str>) -> MenuRow {
    match uri.and_then(crate::primitives::favicon::cached_data_uri) {
        Some(picture) => row.picture(picture),
        None => row,
    }
}

pub type MenuClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

pub fn pick_handlers(
    emit: &Emit,
    picked: SharedString,
    msgs: Vec<Msg>,
    pickable: bool,
) -> (MenuClick, Option<MenuClick>) {
    let any_button = (pickable && answers_every_button(&msgs)).then(|| {
        let (emit, picked, msgs) = (emit.clone(), picked.clone(), msgs.clone());
        Box::new(
            move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
                let button = if event.is_middle_click() {
                    ExtensionMenuButton::Middle
                } else if event.is_right_click() {
                    ExtensionMenuButton::Right
                } else {
                    return;
                };
                cx.stop_propagation();
                pick_with(&emit, &picked, &msgs, button, event, window, cx);
            },
        ) as MenuClick
    });
    let emit = emit.clone();
    let left: MenuClick = Box::new(
        move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
            pick_with(
                &emit,
                &picked,
                &msgs,
                ExtensionMenuButton::Left,
                event,
                window,
                cx,
            );
        },
    );
    (left, any_button)
}

fn pick_with(
    emit: &Emit,
    picked: &SharedString,
    msgs: &[Msg],
    button: ExtensionMenuButton,
    event: &ClickEvent,
    window: &mut Window,
    cx: &mut App,
) {
    crate::press_telemetry::note_menu_pick(picked);
    emit.send(Msg::Menu(None), window, cx);
    for msg in clicked_with(msgs, button, &event.modifiers()) {
        emit.send(msg, window, cx);
    }
}
