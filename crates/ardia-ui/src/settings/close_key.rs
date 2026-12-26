use std::time::Duration;

use gpui::{Context, KeyDownEvent, KeyUpEvent, Subscription, Task, Window};

use super::SettingsWindowView;
use crate::keybindings::CloseWhenReleased;

pub(crate) const LONGEST_REPEAT_DELAY: Duration = Duration::from_millis(2500);

pub(super) struct HeldKey {
    closing: Option<Subscription>,
    _release_never_came: Task<()>,
}

impl SettingsWindowView {
    pub(super) fn close_when_released(
        &mut self,
        _: &CloseWhenReleased,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.held_key.is_some() {
            self.key_repeated(cx);
            return;
        }
        let own = window.window_handle().window_id();
        let view = cx.weak_entity();
        let swallow_repeats = cx.intercept_keystrokes(move |_, window, cx| {
            if window.window_handle().window_id() == own {
                cx.stop_propagation();
                let _ = view.update(cx, |view, cx| view.key_repeated(cx));
            }
        });
        self.hold_key(Some(swallow_repeats), cx);
    }

    pub(super) fn hold_recorded_key(&mut self, cx: &mut Context<Self>) {
        self.hold_key(None, cx);
    }

    pub(super) fn note_key_down(&mut self, event: &KeyDownEvent) {
        self.other_keys_down.insert(event.keystroke.key.clone());
    }

    pub(super) fn key_released(
        &mut self,
        event: &KeyUpEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.other_keys_down.remove(&event.keystroke.key) {
            return;
        }
        if let Some(held) = self.held_key.take()
            && held.closing.is_some()
        {
            self.run_command("closeTab", window, cx);
        }
    }

    pub(super) fn forget_held_keys(&mut self) {
        self.held_key = None;
        self.other_keys_down.clear();
    }

    fn key_repeated(&mut self, cx: &mut Context<Self>) {
        if let Some(held) = self.held_key.take() {
            self.hold_key(held.closing, cx);
        }
    }

    fn hold_key(&mut self, closing: Option<Subscription>, cx: &mut Context<Self>) {
        self.held_key = Some(HeldKey {
            closing,
            _release_never_came: cx.spawn(async move |view, cx| {
                cx.background_executor().timer(LONGEST_REPEAT_DELAY).await;
                let _ = view.update(cx, |view, _| view.forget_held_keys());
            }),
        });
    }
}
