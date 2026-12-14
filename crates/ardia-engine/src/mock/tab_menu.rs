use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::{MockBrowserEngine, MockCall};
use crate::error::EngineError;
use crate::reply::{Reply, Responder};
use crate::types::EngineTabId;
use crate::{
    ExtensionMenuClick, ExtensionMenuItem, TAB_MENU_EXTENSIONS_CAPABILITY,
    TAB_MENU_EXTENSIONS_UNSUPPORTED,
};

type HeldTabMenu = (Responder<Vec<ExtensionMenuItem>>, Vec<ExtensionMenuItem>);
type AskHook = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
pub(super) struct MockTabMenus {
    capabilities: HashSet<String>,
    items: HashMap<EngineTabId, Vec<ExtensionMenuItem>>,
    holds: bool,
    held: Vec<HeldTabMenu>,
    on_ask: Option<AskHook>,
}

impl MockBrowserEngine {
    pub fn set_host_capability(&self, capability: &str, listed: bool) {
        let capabilities = &mut self.state.lock().tab_menus.capabilities;
        if listed {
            capabilities.insert(capability.to_owned());
        } else {
            capabilities.remove(capability);
        }
    }

    pub fn set_extension_tab_menu(&self, tab: EngineTabId, items: Vec<ExtensionMenuItem>) {
        self.state.lock().tab_menus.items.insert(tab, items);
    }

    pub fn on_extension_tab_menu(&self, hook: impl Fn() + Send + Sync + 'static) {
        self.state.lock().tab_menus.on_ask = Some(Arc::new(hook));
    }

    pub fn hold_extension_tab_menus(&self, held: bool) {
        self.state.lock().tab_menus.holds = held;
    }

    pub fn answer_held_extension_tab_menus(&self) -> usize {
        let held = std::mem::take(&mut self.state.lock().tab_menus.held);
        let answered = held.len();
        for (responder, items) in held {
            responder.send(Ok(items));
        }
        answered
    }

    pub(super) fn extension_tab_menu_reply(
        &self,
        tab: EngineTabId,
    ) -> Reply<Vec<ExtensionMenuItem>> {
        let hook = self.state.lock().tab_menus.on_ask.clone();
        if let Some(hook) = hook {
            hook();
        }
        let mut state = self.state.lock();
        if let Err(error) = state.tab(tab) {
            return Reply::err(error);
        }
        if !state
            .tab_menus
            .capabilities
            .contains(TAB_MENU_EXTENSIONS_CAPABILITY)
        {
            return Reply::err(EngineError::Unsupported(TAB_MENU_EXTENSIONS_UNSUPPORTED));
        }
        state.calls.push(MockCall::ExtensionTabMenu(tab));
        let items = state.tab_menus.items.get(&tab).cloned().unwrap_or_default();
        if state.tab_menus.holds {
            let (responder, reply) = Reply::channel();
            state.tab_menus.held.push((responder, items));
            return reply;
        }
        Reply::ok(items)
    }

    pub(super) fn click_extension_tab_menu_reply(
        &self,
        tab: EngineTabId,
        click: &ExtensionMenuClick,
    ) -> Reply<()> {
        let mut state = self.state.lock();
        if let Err(error) = state.tab(tab) {
            return Reply::err(error);
        }
        state
            .calls
            .push(MockCall::ExtensionTabMenuClick(tab, click.clone()));
        Reply::ok(())
    }
}
