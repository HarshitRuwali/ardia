use super::MockBrowserEngine;
use crate::types::EngineTabId;

impl MockBrowserEngine {
    pub fn set_extension_action_svg(
        &self,
        tab: EngineTabId,
        extension_id: &str,
        svg: Option<&str>,
    ) {
        let mut state = self.state.lock();
        let key = (tab, extension_id.to_owned());
        match svg {
            Some(svg) => state.extension_action_svgs.insert(key, svg.to_owned()),
            None => state.extension_action_svgs.remove(&key),
        };
    }
}
