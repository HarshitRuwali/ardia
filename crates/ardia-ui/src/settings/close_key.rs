use std::time::Duration;

use gpui::{Context, KeyDownEvent, KeyUpEvent, Subscription, Task, Window};

use super::SettingsWindowView;
use crate::keybindings::CloseWhenReleased;

pub(crate) const LONGEST_REPEAT_DELAY: Duration = Duration::from_millis(2500);

pub(super) struct Closing {
    _swallow_keys: Subscription,
    _release_never_came: Task<()>,
}

impl SettingsWindowView {
    pub(super) fn close_when_released(
        &mut self,
        _: &CloseWhenReleased,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let own = window.window_handle().window_id();
        let view = cx.weak_entity();
        self.closing = Some(Closing {
            _swallow_keys: cx.intercept_keystrokes(move |_, window, cx| {
                if window.window_handle().window_id() == own {
                    cx.stop_propagation();
                    let _ = view.update(cx, |view, cx| {
                        let release_never_came = Self::forget_unreleased_keys(cx);
                        if let Some(closing) = &mut view.closing {
                            closing._release_never_came = release_never_came;
                        }
                    });
                }
            }),
            _release_never_came: Self::forget_unreleased_keys(cx),
        });
    }

    pub(super) fn note_key_down(&mut self, event: &KeyDownEvent) {
        if self.closing.is_none() && !event.is_held {
            self.other_keys_down.insert(event.keystroke.key.clone());
        }
    }

    pub(super) fn key_released(
        &mut self,
        event: &KeyUpEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let other_key = self.other_keys_down.remove(&event.keystroke.key);
        if !other_key && self.closing.take().is_some() {
            self.run_command("closeTab", window, cx);
        }
    }

    pub(super) fn forget_keys(&mut self) {
        self.closing = None;
        self.other_keys_down.clear();
    }

    fn forget_unreleased_keys(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |view, cx| {
            cx.background_executor().timer(LONGEST_REPEAT_DELAY).await;
            let _ = view.update(cx, |view, _| view.forget_keys());
        })
    }
}
