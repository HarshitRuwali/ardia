use super::*;
use crate::{ExtensionHide, ExtensionTabs};

impl ExtensionTabs for MacEngine {
    fn supports_show_hidden_by_extension(&self) -> bool {
        true
    }

    fn supports_hide_for_extension(&self) -> bool {
        true
    }

    fn hide_for_extension(&self, tab: EngineTabId, extension: &str) -> EngineResult<ExtensionHide> {
        let command = TabCommand::HideForExtension {
            extension: extension.to_owned(),
        };
        command.validate()?;
        typed(self.tab_call(tab, &command, false)?)
    }
}
