use super::ops::payload_of;
use super::*;
use crate::extension_tabs::{
    ExtensionHide, ExtensionTabs, LAZY_TABS_CAPABILITY, LazyTab, extension_id_of,
};

pub(super) fn tab_event(
    name: &str,
    info: &mut TabInfo,
    tab: EngineTabId,
    data: &Value,
) -> Option<EngineEvent> {
    if name == "activationRequested" {
        return Some(EngineEvent::ActivationRequested {
            tab,
            reason: "extension".into(),
            from_other_app: false,
        });
    }
    let hidden = data.get("hidden").and_then(Value::as_bool).unwrap_or(false);
    info.hide.hidden = hidden;
    info.hide.extension = extension_id_of(data.get("extension")).filter(|_| hidden);
    Some(EngineEvent::HiddenByExtensionChanged {
        tab,
        hidden,
        extension: info.hide.extension.clone(),
    })
}

pub(super) fn inserted_report(info: &TabInfo, tab: EngineTabId) -> Option<EngineEvent> {
    info.hide
        .hidden
        .then(|| EngineEvent::HiddenByExtensionChanged {
            tab,
            hidden: true,
            extension: info.hide.extension.clone(),
        })
}

impl<T: DesktopTransport> DesktopEngine<T> {
    fn host_has(&self, capability: &str) -> bool {
        if !self.transport.has_host_calls() {
            return false;
        }
        let known = self.shared.state.lock().host_capabilities.clone();
        let capabilities = match known {
            Some(known) => known,
            None => {
                let Ok(info) = self.sync("host.info", json!({}), 0) else {
                    return false;
                };
                let listed: Vec<String> = info
                    .get("capabilities")
                    .and_then(Value::as_array)
                    .map(|list| {
                        list.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                self.shared.state.lock().host_capabilities = Some(listed.clone());
                listed
            }
        };
        capabilities.iter().any(|known| known == capability)
    }

    fn hosts_extension_hides(&self) -> bool {
        match self.transport.backend() {
            EngineBackend::Linux => self.transport.has_host_calls() && self.transport.speaks_v2(),
            EngineBackend::Windows => self.transport.has_host_calls(),
            _ => false,
        }
    }

    fn tab_op_answer(&self, tab: EngineTabId, command: &TabCommand) -> EngineResult<Value> {
        self.now("tab.op", self.tab_target(tab, payload_of(command)?))
    }
}

impl<T: DesktopTransport> ExtensionTabs for DesktopEngine<T> {
    fn supports_show_hidden_by_extension(&self) -> bool {
        self.hosts_extension_hides()
    }

    fn supports_hide_for_extension(&self) -> bool {
        self.hosts_extension_hides()
    }

    fn hide_for_extension(&self, tab: EngineTabId, extension: &str) -> EngineResult<ExtensionHide> {
        let command = TabCommand::HideForExtension {
            extension: extension.to_owned(),
        };
        command.validate()?;
        if !self.hosts_extension_hides() {
            return Err(EngineError::Unsupported(
                "hide a tab again for an extension with this host",
            ));
        }
        self.require_host("hide tabs for an extension")?;
        let answer = if self.backend() == EngineBackend::Windows {
            let (args, native) =
                self.tab_call(tab, "hideForExtension", json!({ "extension": extension }))?;
            self.sync("tab.call", args, native)?
        } else {
            self.tab_op_answer(tab, &command)?
        };
        serde_json::from_value(answer.clone())
            .map_err(|_| EngineError::BadReply(format!("hideForExtension answered {answer}")))
    }

    fn supports_lazy_tabs(&self) -> bool {
        matches!(
            self.transport.backend(),
            EngineBackend::Linux | EngineBackend::Windows
        ) && self.host_has(LAZY_TABS_CAPABILITY)
    }

    fn open_lazy_tab(&self, window: EngineWindowId, request: LazyTab) -> EngineResult<EngineTabId> {
        self.on_owner()?;
        let state = request.state.filter(|state| !state.is_empty());
        if request.url.trim().is_empty() && state.is_none() {
            return Err(EngineError::bad_argument(
                "a tab opened without loading needs a URL or saved history",
            ));
        }
        if !self.supports_lazy_tabs() {
            return Err(EngineError::Unsupported(
                "open a tab without loading it with this host",
            ));
        }
        let (tab, key, native, profile) = {
            let mut state = self.shared.state.lock();
            let native = state.window(window)?.native;
            let profile = state.profile(request.profile)?.to_owned();
            let (tab, key) = state.open(window, request.profile, false);
            (tab, key, native, profile)
        };
        let mut args = json!({
            "key": key,
            "url": request.url,
            "profile": profile,
            "background": true,
            "lazy": true,
        });
        if let Some(title) = request.title.filter(|title| !title.is_empty()) {
            args["title"] = json!(title);
        }
        if let Some(state) = state {
            args["state"] = json!(state);
        }
        self.create(tab, args, native);
        Ok(tab)
    }
}
