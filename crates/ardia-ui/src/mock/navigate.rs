use ardia_state::{Action, PageUpdate, TabId, WindowId};

use super::{HostCall, MockUiHost};

impl MockUiHost {
    pub(super) fn navigate(&self, window: WindowId, tab: TabId, input: String) {
        self.record(HostCall::Navigate {
            window,
            tab: tab.clone(),
            input: input.clone(),
        });
        self.act(Action::Navigate {
            tab: tab.clone(),
            input,
        });
        let pending = self.store.read(|state| {
            state
                .tab(tab.as_str())
                .and_then(|t| t.live.navigation.clone())
        });
        if let Some(url) = pending {
            self.act(Action::UpdatePage {
                tab,
                update: PageUpdate {
                    url: Some(url),
                    loading: Some(false),
                    progress: Some(1.0),
                    ..PageUpdate::default()
                },
            });
        }
    }
}
