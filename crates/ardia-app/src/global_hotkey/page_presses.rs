use std::sync::atomic::{AtomicU64, Ordering};

pub static PAGE_PRESSES: PagePresses = PagePresses::new();

pub fn ignores(command: &str, engine_says_repeat: bool) -> bool {
    if command == super::SEARCH_COMMAND {
        return PAGE_PRESSES.still_held(engine_says_repeat);
    }
    engine_says_repeat && ardia_ui::held_keys::runs_once_per_press(command)
}

pub struct PagePresses {
    key_ups: AtomicU64,
    at_last_press: AtomicU64,
}

impl PagePresses {
    pub const fn new() -> Self {
        PagePresses {
            key_ups: AtomicU64::new(0),
            at_last_press: AtomicU64::new(0),
        }
    }

    pub fn key_is_up(&self) {
        self.key_ups.fetch_add(1, Ordering::AcqRel);
    }

    pub fn still_held(&self, engine_says_repeat: bool) -> bool {
        let now = self.key_ups.load(Ordering::Acquire);
        let before = self.at_last_press.swap(now, Ordering::AcqRel);
        engine_says_repeat && now != 0 && now == before
    }
}

impl Default for PagePresses {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::{PagePresses, ignores};

    #[test]
    fn a_page_repeat_of_the_sidebar_shortcut_is_ignored_without_a_key_watcher() {
        for (command, held) in [
            ("toggleSidebar", true),
            ("toggleSidebarSide", false),
            ("nextTab", false),
            ("zoomIn", false),
            ("plugin:p", false),
        ] {
            assert!(!ignores(command, false), "{command}: a new press");
            assert_eq!(ignores(command, true), held, "{command}");
        }
    }

    #[test]
    fn a_page_press_is_a_repeat_only_while_its_key_was_never_seen_up() {
        let presses = PagePresses::new();
        assert!(!presses.still_held(true), "nobody watches the key");
        presses.key_is_up();
        assert!(!presses.still_held(false));
        assert!(presses.still_held(true) && presses.still_held(true));
        presses.key_is_up();
        assert!(
            !presses.still_held(true),
            "Chromium missed the release that the search bar got"
        );
        assert!(presses.still_held(true));
        assert!(!presses.still_held(false), "a new press");
    }
}
