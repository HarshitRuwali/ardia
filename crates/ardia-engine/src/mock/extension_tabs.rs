use super::*;
use crate::extension_tabs::ExtensionHide;

#[derive(Default)]
pub(super) struct MockExtensionTabs {
    refuses_show: bool,
    lacks_show: bool,
    lacks_hide: bool,
    lazy: MockLazyTabs,
    hide_answer: Option<ExtensionHide>,
}

#[derive(Default)]
struct MockLazyTabs {
    offered: bool,
    fails: bool,
}

pub(super) fn show_hidden(
    state: &mut MockState,
    tab: EngineTabId,
    events: &mut Vec<EngineEvent>,
) -> EngineResult<()> {
    if state.extension_tabs.lacks_show {
        return Err(EngineError::Unsupported(
            "show a tab hidden by an extension with this host",
        ));
    }
    if state.extension_tabs.refuses_show {
        return Err(EngineError::failed(
            "the engine refused to show the hidden tab",
        ));
    }
    let entry = state.tab(tab)?;
    entry.info.hide.extension = None;
    if std::mem::replace(&mut entry.info.hide.hidden, false) {
        events.push(EngineEvent::HiddenByExtensionChanged {
            tab,
            hidden: false,
            extension: None,
        })
    }
    Ok(())
}

impl MockBrowserEngine {
    pub fn refuse_show_hidden(&self, refuse: bool) {
        self.state.lock().extension_tabs.refuses_show = refuse;
    }

    pub fn lack_show_hidden(&self, lacks: bool) {
        self.state.lock().extension_tabs.lacks_show = lacks;
    }

    pub fn lack_hide_for_extension(&self, lacks: bool) {
        self.state.lock().extension_tabs.lacks_hide = lacks;
    }

    pub fn offer_lazy_tabs(&self, offers: bool) {
        self.state.lock().extension_tabs.lazy.offered = offers;
    }

    pub fn fail_lazy_tabs(&self, fails: bool) {
        self.state.lock().extension_tabs.lazy.fails = fails;
    }

    pub fn answer_hide_for_extension(&self, answer: Option<ExtensionHide>) {
        self.state.lock().extension_tabs.hide_answer = answer;
    }

    pub fn simulate_hidden_by_extension(&self, tab: EngineTabId, hidden: bool) -> EngineResult<()> {
        self.simulate_hidden_by(tab, hidden, None)
    }

    pub fn simulate_hidden_by(
        &self,
        tab: EngineTabId,
        hidden: bool,
        extension: Option<&str>,
    ) -> EngineResult<()> {
        let extension = extension.filter(|_| hidden).map(str::to_owned);
        let changed = {
            let mut state = self.state.lock();
            let entry = state.tab(tab)?;
            let was_hidden = std::mem::replace(&mut entry.info.hide.hidden, hidden);
            let was_by = std::mem::replace(&mut entry.info.hide.extension, extension.clone());
            was_hidden != hidden || was_by != extension
        };
        if changed {
            self.bus.publish(EngineEvent::HiddenByExtensionChanged {
                tab,
                hidden,
                extension,
            });
        }
        Ok(())
    }
}

impl ExtensionTabs for MockBrowserEngine {
    fn supports_show_hidden_by_extension(&self) -> bool {
        !self.state.lock().extension_tabs.lacks_show
    }

    fn supports_hide_for_extension(&self) -> bool {
        !self.state.lock().extension_tabs.lacks_hide
    }

    fn supports_lazy_tabs(&self) -> bool {
        self.state.lock().extension_tabs.lazy.offered
    }

    fn open_lazy_tab(&self, window: EngineWindowId, request: LazyTab) -> EngineResult<EngineTabId> {
        let mut events = Vec::new();
        let tab = {
            let mut state = self.state.lock();
            state.require_started()?;
            if !state.extension_tabs.lazy.offered {
                return Err(EngineError::Unsupported(
                    "open a tab without loading it with this host",
                ));
            }
            if state.extension_tabs.lazy.fails {
                return Err(EngineError::failed("the host couldn't open the tab"));
            }
            if request.url.trim().is_empty() && request.state.as_deref().is_none_or(str::is_empty) {
                return Err(EngineError::bad_argument(
                    "a tab opened without loading needs a URL or saved history",
                ));
            }
            state.window(window)?;
            state.profile(request.profile)?;
            let tab = state.add_tab(window, &request.url, request.profile, false, &mut events);
            if let Some(entry) = state.tabs.get_mut(&tab) {
                entry.info.url = request.url.clone();
                entry.info.title = request.title.clone().unwrap_or_default();
                entry.info.discarded = true;
            }
            state.calls.push(MockCall::OpenLazyTab(tab, request));
            tab
        };
        self.publish_all(events);
        Ok(tab)
    }

    fn hide_for_extension(&self, tab: EngineTabId, extension: &str) -> EngineResult<ExtensionHide> {
        let command = TabCommand::HideForExtension {
            extension: extension.to_owned(),
        };
        command.validate()?;
        let mut events = Vec::new();
        let answer = {
            let mut state = self.state.lock();
            state.tab(tab)?;
            if state.extension_tabs.lacks_hide {
                return Err(EngineError::Unsupported(
                    "hide a tab again for an extension with this host",
                ));
            }
            let answer = match state.extension_tabs.hide_answer {
                Some(answer) => answer,
                None => {
                    let entry = state.tab(tab)?;
                    let was_hidden = std::mem::replace(&mut entry.info.hide.hidden, true);
                    let was_by = entry.info.hide.extension.replace(extension.to_owned());
                    if !was_hidden || was_by.as_deref() != Some(extension) {
                        events.push(EngineEvent::HiddenByExtensionChanged {
                            tab,
                            hidden: true,
                            extension: Some(extension.to_owned()),
                        });
                    }
                    ExtensionHide {
                        hidden: true,
                        pending: false,
                    }
                }
            };
            state.calls.push(MockCall::Tab(tab, command));
            answer
        };
        self.publish_all(events);
        Ok(answer)
    }
}
