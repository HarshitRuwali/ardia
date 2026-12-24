use crate::error::EngineError;
use crate::reply::Reply;

pub trait ClipboardText {
    fn read_clipboard_text(&self, _only_private: bool) -> Reply<String> {
        Reply::err(EngineError::Unsupported("read the clipboard"))
    }

    fn write_private_clipboard_text(&self, _text: &str) {}
}
