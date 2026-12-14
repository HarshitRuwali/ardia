use std::collections::HashMap;

use ardia_engine::ExtensionMenuClick;
use ardia_state::TabId;

use super::{HostCall, MockUiHost};
use crate::host::TabMenuExtensions;

#[derive(Default)]
pub(super) struct TabMenuRecord {
    shown: HashMap<TabId, TabMenuExtensions>,
    asks: Vec<TabId>,
}

impl MockUiHost {
    pub fn set_menu_pick(&self, pick: Option<Option<String>>) {
        self.recorded.lock().menu_pick = pick;
    }

    pub fn hold_menus(&self) {
        self.recorded.lock().held_menus = Some(Vec::new());
    }

    pub fn resolve_menu(&self, pick: Option<String>) -> bool {
        let sender = {
            let mut recorded = self.recorded.lock();
            let sender = recorded
                .held_menus
                .as_mut()
                .and_then(|held| (!held.is_empty()).then(|| held.remove(0)));
            if recorded
                .held_menus
                .as_ref()
                .is_none_or(|held| held.is_empty())
            {
                recorded.native_menu_open = false;
            }
            sender
        };
        if let Some(sender) = sender {
            let _ = sender.send(pick);
            true
        } else {
            false
        }
    }

    pub fn tab_menu_extension_asks(&self) -> Vec<TabId> {
        self.recorded.lock().tab_menus.asks.clone()
    }

    pub fn set_tab_menu_extensions(&self, tab: &TabId, shown: TabMenuExtensions) {
        self.recorded
            .lock()
            .tab_menus
            .shown
            .insert(tab.clone(), shown);
    }

    pub(super) fn tab_menu_shown(&self, tab: &TabId) -> TabMenuExtensions {
        self.recorded
            .lock()
            .tab_menus
            .shown
            .get(tab)
            .cloned()
            .unwrap_or_default()
    }

    pub(super) fn ask_tab_menu(&self, tab: TabId) {
        self.recorded.lock().tab_menus.asks.push(tab);
    }

    pub(super) fn click_tab_menu(&self, tab: TabId, click: ExtensionMenuClick) {
        self.record(HostCall::TabMenuExtensionClick(tab, click));
    }
}
