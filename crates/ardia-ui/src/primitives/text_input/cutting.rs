use gpui::{Context, Window};

use super::{CutSelected, TextInput};

impl TextInput {
    pub(super) fn cut_selection(&mut self, cx: &mut Context<Self>) -> bool {
        let copied = self.copy_selection(cx);
        if copied {
            self.delete_selection(cx);
        }
        copied
    }

    pub(super) fn cut_selected(&mut self, _: &CutSelected, _: &mut Window, cx: &mut Context<Self>) {
        if self.has_completion() || !self.cut_selection(cx) {
            cx.propagate();
        }
    }
}
