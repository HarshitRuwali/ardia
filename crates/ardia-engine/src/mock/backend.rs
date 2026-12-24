use super::MockBrowserEngine;
use crate::ClipboardText;
use crate::error::EngineError;
use crate::reply::Reply;
use crate::types::EngineBackend;

impl MockBrowserEngine {
    pub fn reporting(self, backend: EngineBackend) -> Self {
        self.report_backend(backend);
        self
    }

    pub fn with_private_clipboard(self) -> Self {
        self.state.lock().clipboard = Some(String::new());
        self
    }

    pub fn report_backend(&self, backend: EngineBackend) {
        *self.reported_backend.write() = backend;
    }
}

impl ClipboardText for MockBrowserEngine {
    fn read_clipboard_text(&self, _only_private: bool) -> Reply<String> {
        match self.state.lock().clipboard.clone() {
            Some(text) => Reply::ok(text),
            None => Reply::err(EngineError::Unsupported("read the clipboard")),
        }
    }

    fn write_private_clipboard_text(&self, text: &str) {
        if let Some(clipboard) = &mut self.state.lock().clipboard {
            *clipboard = text.to_owned();
        }
    }
}
