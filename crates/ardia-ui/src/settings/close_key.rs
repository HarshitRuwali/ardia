use std::collections::HashSet;
use std::time::Duration;

use gpui::{
    Context, InteractiveElement, KeyDownEvent, KeyUpEvent, Subscription, Task, Window,
};

use super::SettingsWindowView;
use crate::keybindings::CloseWhenReleased;

pub(crate) const LOST_RELEASE_TIMEOUT: Duration = Duration::from_millis(2500);

#[derive(Default)]
pub(super) struct HeldKeys {
    closing: Option<Closing>,
    others: HashSet<String>,
}

struct Closing {
    _swallow_keys: Subscription,
    _release_never_came: Task<()>,
}

pub(super) fn listen<E: InteractiveElement>(root: E, cx: &mut Context<SettingsWindowView>) -> E {
    root.capture_key_down(cx.listener(SettingsWindowView::note_key_down))
        .capture_key_up(cx.listener(SettingsWindowView::key_released))
        .on_action(cx.listener(SettingsWindowView::close_when_released))
}

impl SettingsWindowView {
    fn close_when_released(
        &mut self,
        _: &CloseWhenReleased,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let own = window.window_handle().window_id();
        let view = cx.weak_entity();
        self.held_keys.closing = Some(Closing {
            _swallow_keys: cx.intercept_keystrokes(move |_, window, cx| {
                if window.window_handle().window_id() == own {
                    cx.stop_propagation();
                    let _ = view.update(cx, |view, cx| {
                        let release_never_came = Self::forget_unreleased_keys(cx);
                        if let Some(closing) = &mut view.held_keys.closing {
                            closing._release_never_came = release_never_came;
                        }
                    });
                }
            }),
            _release_never_came: Self::forget_unreleased_keys(cx),
        });
    }

    fn note_key_down(
        &mut self,
        event: &KeyDownEvent,
        _: &mut Window,
        _: &mut Context<Self>,
    ) {
        let keystroke = &event.keystroke;
        if !(keystroke.modifiers.platform || keystroke.modifiers.control) {
            self.away = false;
        }
        if self.held_keys.closing.is_none() && !event.is_held {
            self.held_keys.others.insert(keystroke.key.clone());
        }
    }

    fn key_released(
        &mut self,
        event: &KeyUpEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let other_key = self.held_keys.others.remove(&event.keystroke.key);
        if !other_key && self.held_keys.closing.take().is_some() {
            self.run_command("closeTab", window, cx);
        }
    }

    fn forget_unreleased_keys(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |view, cx| {
            cx.background_executor().timer(LOST_RELEASE_TIMEOUT).await;
            let _ = view.update(cx, |view, _| view.held_keys = HeldKeys::default());
        })
    }
}
