use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

use ardia_engine::NativeViewHandle;
use gpui_platform::NativeViewNotice;
use serde_json::Value;

type Listener = Rc<dyn Fn(NativeViewNotice) -> bool>;

thread_local! {
    static LISTENER: RefCell<Option<Listener>> = const { RefCell::new(None) };
    static WAITING_FOCUS: RefCell<VecDeque<u64>> = const { RefCell::new(VecDeque::new()) };
}

pub(crate) fn listen(listener: Listener) -> bool {
    LISTENER.replace(Some(listener)).is_none()
}

pub(crate) fn listening() -> bool {
    LISTENER.with_borrow(Option::is_some)
}

pub(crate) fn stop_listening() {
    WAITING_FOCUS.take();
    drop(LISTENER.take());
}

pub(crate) fn tell(notice: NativeViewNotice) -> bool {
    if let NativeViewNotice::Gone(page) = notice {
        WAITING_FOCUS.with_borrow_mut(|waiting| waiting.retain(|waiting| *waiting != page));
        guarded(|| {
            ardia_app::hosted_desktop::page_view_gone(NativeViewHandle(
                page as usize as *mut c_void,
            ));
        });
    }
    let taken = heard(notice);
    if let NativeViewNotice::Focused(page) = notice {
        WAITING_FOCUS.with_borrow_mut(|waiting| {
            if taken {
                waiting.clear();
            } else {
                waiting.push_back(page);
            }
        });
    }
    taken
}

pub(crate) fn tell_waiting_focus() {
    for _ in 0..WAITING_FOCUS.with_borrow(VecDeque::len) {
        let Some(page) = WAITING_FOCUS.with_borrow_mut(VecDeque::pop_front) else {
            return;
        };
        if !heard(NativeViewNotice::Focused(page)) {
            log::warn!("GPUI didn't take a page's focus");
        }
    }
}

fn heard(notice: NativeViewNotice) -> bool {
    let Some(listener) = LISTENER.with_borrow(Clone::clone) else {
        return true;
    };
    let mut taken = true;
    guarded(|| taken = listener(notice));
    taken
}

fn guarded(act: impl FnOnce()) {
    if catch_unwind(AssertUnwindSafe(act)).is_err() {
        log::error!("a GPUI native view notice panicked on the engine's loop");
    }
}

pub(crate) fn parse_notice(json: &str) -> Option<NativeViewNotice> {
    let value: Value = serde_json::from_str(json).ok()?;
    let page = value.get("page")?.as_str()?.parse::<u64>().ok()?;
    if page == 0 {
        return None;
    }
    match value.get("event")?.as_str()? {
        "focused" => Some(NativeViewNotice::Focused(page)),
        "gone" => Some(NativeViewNotice::Gone(page)),
        "pointer_locked" => Some(NativeViewNotice::PointerLock(page, true)),
        "pointer_unlocked" => Some(NativeViewNotice::PointerLock(page, false)),
        "committed" => value
            .get("seq")?
            .as_str()?
            .parse::<u64>()
            .ok()
            .filter(|seq| *seq != 0)
            .map(|seq| NativeViewNotice::Committed(page, seq)),
        _ => None,
    }
}

pub(crate) fn notice_watch_ended(json: &str) -> bool {
    serde_json::from_str::<Value>(json)
        .ok()
        .is_none_or(|value| value.get("error").is_some())
}
