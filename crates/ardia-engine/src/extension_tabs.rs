use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

use crate::error::{EngineError, EngineResult};
use crate::types::{EngineProfileId, EngineTabId, EngineWindowId, lenient_bool};

pub trait ExtensionTabs {
    fn supports_show_hidden_by_extension(&self) -> bool {
        false
    }

    fn supports_hide_for_extension(&self) -> bool {
        false
    }

    fn supports_lazy_tabs(&self) -> bool {
        false
    }

    fn open_lazy_tab(
        &self,
        _window: EngineWindowId,
        _request: LazyTab,
    ) -> EngineResult<EngineTabId> {
        Err(EngineError::Unsupported(
            "open a tab without loading it with this host",
        ))
    }

    fn hide_for_extension(
        &self,
        _tab: EngineTabId,
        _extension: &str,
    ) -> EngineResult<ExtensionHide> {
        Err(EngineError::Unsupported(
            "hide a tab again for an extension with this host",
        ))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TabHideInfo {
    #[serde(rename = "hiddenByExtension")]
    pub hidden: bool,
    #[serde(rename = "extension", deserialize_with = "lenient_extension_id")]
    pub extension: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ExtensionHide {
    #[serde(deserialize_with = "lenient_bool")]
    pub hidden: bool,
    #[serde(deserialize_with = "lenient_bool")]
    pub pending: bool,
}

pub fn extension_id_of(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
}

fn lenient_extension_id<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    let value = Value::deserialize(deserializer)?;
    Ok(extension_id_of(Some(&value)))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LazyTab {
    pub url: String,
    pub title: Option<String>,
    pub state: Option<String>,
    pub profile: EngineProfileId,
}

pub const LAZY_TABS_CAPABILITY: &str = "ArdiaShell.lazyTabs";
