use std::cell::Cell;

thread_local! {
    static POPUP_LOST_KEYBOARD_AT: Cell<Option<u32>> = const { Cell::new(None) };
}

#[cfg(feature = "x11")]
pub(crate) fn popup_lost_keyboard(server_time: u32) {
    POPUP_LOST_KEYBOARD_AT.set(Some(server_time));
}

#[allow(missing_docs)]
pub fn x11_popup_lost_keyboard_since(server_time: u32) -> bool {
    let lost = POPUP_LOST_KEYBOARD_AT.get();
    lost.is_some_and(|lost| lost.wrapping_sub(server_time) <= u32::MAX / 2)
}

#[cfg(all(test, feature = "x11"))]
mod tests {
    use super::{popup_lost_keyboard, x11_popup_lost_keyboard_since as lost_since};

    #[test]
    fn a_loss_counts_for_presses_up_to_its_own_time_also_when_the_clock_wraps() {
        assert!(!lost_since(5));
        popup_lost_keyboard(5);
        assert!(lost_since(5) && lost_since(4) && lost_since(u32::MAX));
        assert!(!lost_since(6));
    }
}
