use serde::{Deserialize, Serialize};

use crate::types::lenient_bool;

pub const TAB_MENU_EXTENSIONS_CAPABILITY: &str = "ArdiaShell.tabMenuExtensions";
pub const TAB_MENU_EXTENSIONS_UNSUPPORTED: &str = "show extension items on the tab menu";
pub const EXTENSION_MENU_DEPTH: usize = 8;
pub const EXTENSION_MENU_ITEMS: usize = 1000;
pub const EXTENSION_MENU_ICON_BYTES: usize = 256 * 1024;
const EXTENSION_MENU_ICON_PREFIX: &str = "data:image/png;base64,";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExtensionMenuItemKind {
    Checkbox,
    Radio,
    Separator,
    #[default]
    #[serde(other)]
    Normal,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ExtensionMenuItem {
    pub extension: String,
    pub id: String,
    pub title: String,
    #[serde(rename = "type")]
    pub kind: ExtensionMenuItemKind,
    #[serde(deserialize_with = "lenient_bool")]
    pub checked: bool,
    pub enabled: bool,
    pub icon: Option<String>,
    pub children: Vec<ExtensionMenuItem>,
}

impl Default for ExtensionMenuItem {
    fn default() -> Self {
        Self {
            extension: String::new(),
            id: String::new(),
            title: String::new(),
            kind: ExtensionMenuItemKind::Normal,
            checked: false,
            enabled: true,
            icon: None,
            children: Vec::new(),
        }
    }
}

impl ExtensionMenuItem {
    pub fn kept(items: Vec<ExtensionMenuItem>) -> Vec<ExtensionMenuItem> {
        let mut budget = EXTENSION_MENU_ITEMS;
        Self::kept_at(items, 1, &mut budget)
    }

    fn kept_at(
        items: Vec<ExtensionMenuItem>,
        depth: usize,
        budget: &mut usize,
    ) -> Vec<ExtensionMenuItem> {
        let mut kept = Vec::new();
        for mut item in items {
            if *budget == 0 {
                break;
            }
            *budget -= 1;
            item.icon = item.icon.filter(|icon| {
                icon.starts_with(EXTENSION_MENU_ICON_PREFIX)
                    && icon.len() <= EXTENSION_MENU_ICON_BYTES
            });
            let submenu = !item.children.is_empty();
            item.children =
                if depth < EXTENSION_MENU_DEPTH && item.kind == ExtensionMenuItemKind::Normal {
                    Self::kept_at(std::mem::take(&mut item.children), depth + 1, budget)
                } else {
                    Vec::new()
                };
            if submenu && item.children.is_empty() {
                continue;
            }
            kept.push(item);
        }
        kept
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ExtensionMenuButton {
    #[default]
    Left,
    Middle,
    Right,
}

impl ExtensionMenuButton {
    pub fn code(self) -> u8 {
        match self {
            ExtensionMenuButton::Left => 0,
            ExtensionMenuButton::Middle => 1,
            ExtensionMenuButton::Right => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ExtensionMenuModifier {
    Shift,
    Alt,
    Ctrl,
    MacCtrl,
    Command,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct ExtensionMenuClick {
    pub extension: String,
    pub id: String,
    pub button: ExtensionMenuButton,
    pub modifiers: Vec<ExtensionMenuModifier>,
}
