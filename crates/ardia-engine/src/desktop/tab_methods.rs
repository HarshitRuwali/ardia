use super::*;
use crate::ExtensionTabs;

impl<T: DesktopTransport> DesktopEngine<T> {
    pub(super) fn other_tab_command(
        &self,
        tab: EngineTabId,
        command: TabCommand,
    ) -> EngineResult<()> {
        match command {
            TabCommand::NoteAppPageShown { .. } if self.backend() != EngineBackend::Linux => Ok(()),
            TabCommand::ShowHiddenByExtension if !self.supports_show_hidden_by_extension() => Err(
                EngineError::Unsupported("show a tab hidden by an extension with this host"),
            ),
            TabCommand::ShowHiddenByExtension if self.backend() == EngineBackend::Windows => {
                let (args, native) = self.tab_call(tab, "showHiddenByExtension", json!({}))?;
                self.sync("tab.call", args, native).map(|_| ())
            }
            TabCommand::HideForExtension { extension } => {
                self.hide_for_extension(tab, &extension).map(|_| ())
            }
            other => match tab_method(&other) {
                Some((method, args)) => {
                    let (args, native) = self.tab_call(tab, method, args)?;
                    self.fire("tab.call", args, native)
                }
                None => self.tab_op_command(tab, other),
            },
        }
    }
}

fn tab_method(command: &TabCommand) -> Option<(&'static str, Value)> {
    Some(match command {
        TabCommand::LoadUrl {
            url,
            user_initiated,
        } => (
            "loadUrl",
            json!({ "url": url, "userInitiated": user_initiated }),
        ),
        TabCommand::GoBack => ("goBack", json!({})),
        TabCommand::GoForward => ("goForward", json!({})),
        TabCommand::GoToOffset { offset } => ("goToOffset", json!({ "offset": offset })),
        TabCommand::Reload => ("reload", json!({})),
        TabCommand::ReloadIgnoringCache => ("forceReload", json!({})),
        TabCommand::Stop => ("stopLoading", json!({})),
        TabCommand::SetMuted { muted } => ("setMuted", json!({ "muted": muted })),
        TabCommand::Focus => ("focus", json!({})),
        TabCommand::Find { text, forward } => ("find", json!({ "text": text, "forward": forward })),
        TabCommand::StopFinding => ("stopFinding", json!({})),
        TabCommand::ZoomStep { direction } => ("zoomStep", json!({ "direction": direction })),
        TabCommand::ExecuteJavaScript { code, frame: None } => {
            ("executeJavaScript", json!({ "code": code }))
        }
        TabCommand::ShowDevTools => ("showDevTools", json!({})),
        TabCommand::ShowDevToolsPanel { panel } => ("showDevTools", json!({ "panel": panel })),
        TabCommand::OpenBlockedPopup { popup_id, always } => (
            "openBlockedPopup",
            json!({ "id": popup_id, "always": always }),
        ),
        TabCommand::ResolveUnresponsive { terminate } => {
            ("resolveUnresponsive", json!({ "terminate": terminate }))
        }
        _ => return None,
    })
}
