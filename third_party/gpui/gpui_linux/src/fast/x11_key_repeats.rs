use std::collections::{BTreeSet, VecDeque};

use x11rb::{
    protocol::{
        Event, xkb,
        xproto::{KeyPressEvent, Keycode, Timestamp},
    },
    xcb_ffi::XCBConnection,
};

use crate::linux::get_reply;

const REMEMBERED: usize = 256;

type KeyTime = (Keycode, Timestamp);

#[derive(Default)]
pub(crate) struct KeyRepeats {
    down: BTreeSet<Keycode>,
    down_on_arrival: BTreeSet<Keycode>,
    arrived: Option<Timestamp>,
    released: Option<KeyTime>,
    repeats: VecDeque<KeyTime>,
}

pub(crate) fn ask_for_real_releases_only(xcb: &XCBConnection) -> anyhow::Result<()> {
    get_reply(
        || "X11 XkbPerClientFlags for detectable auto-repeat failed.",
        xkb::per_client_flags(
            xcb,
            xkb::ID::USE_CORE_KBD.into(),
            xkb::PerClientFlag::DETECTABLE_AUTO_REPEAT,
            xkb::PerClientFlag::DETECTABLE_AUTO_REPEAT,
            xkb::BoolCtrl::default(),
            xkb::BoolCtrl::default(),
            xkb::BoolCtrl::default(),
        ),
    )
    .map(drop)
}

fn key_time(event: &KeyPressEvent) -> KeyTime {
    (event.detail, event.time)
}

fn is_in(keys_from_8_up: &[u8], key: Keycode) -> bool {
    let byte = usize::from(key / 8).checked_sub(1);
    let byte = byte.and_then(|at| keys_from_8_up.get(at));
    byte.is_some_and(|byte| byte & (1 << (key % 8)) != 0)
}

fn is_after(time: Timestamp, other: Timestamp) -> bool {
    (1..=Timestamp::MAX / 2).contains(&time.wrapping_sub(other))
}

impl KeyRepeats {
    pub(crate) fn observe(&mut self, event: &Event) {
        match event {
            Event::KeyPress(press) => self.pressed(key_time(press)),
            Event::KeyRelease(release) => self.released(key_time(release)),
            Event::KeymapNotify(keymap) => self.keys_are(|key| is_in(&keymap.keys, key)),
            Event::XinputFocusIn(arrival) | Event::XinputEnter(arrival) => {
                self.arrived = Some(arrival.time);
            }
            _ => {}
        }
    }

    fn keys_are(&mut self, is_down: impl Fn(Keycode) -> bool) {
        self.down.retain(|key| is_down(*key));
        self.down_on_arrival = (8..=Keycode::MAX)
            .filter(|key| is_down(*key) && !self.down.contains(key))
            .collect();
        self.arrived = None;
    }

    fn released(&mut self, release: KeyTime) {
        self.down.remove(&release.0);
        self.down_on_arrival.remove(&release.0);
        self.released = Some(release);
    }

    fn pressed(&mut self, press: KeyTime) {
        let (key, time) = press;
        let after_a_fake_release = self.released.take() == Some(press);
        let held_since_before = self.down_on_arrival.remove(&key)
            && self.arrived.is_some_and(|arrived| is_after(time, arrived));
        let already_down = !self.down.insert(key);
        if after_a_fake_release || held_since_before || already_down {
            self.repeats.push_back(press);
        }
    }

    pub(crate) fn forget_dispatched(&mut self) {
        let old = self.repeats.len().saturating_sub(REMEMBERED);
        self.repeats.drain(..old);
    }

    pub(crate) fn is_repeat(&self, event: &KeyPressEvent) -> bool {
        self.repeats.contains(&key_time(event))
    }
}

#[cfg(test)]
mod tests {
    use super::{Event, KeyPressEvent, KeyRepeats, KeyTime, Keycode, REMEMBERED, Timestamp};
    use x11rb::protocol::xproto::KeymapNotifyEvent;

    const K: Keycode = 45;
    const J: Keycode = 44;

    impl KeyRepeats {
        fn marked(&self, (detail, time): KeyTime) -> bool {
            self.is_repeat(&KeyPressEvent {
                detail,
                time,
                ..Default::default()
            })
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Step {
        Press(Keycode),
        LetGo(Keycode),
        Repeat,
        FocusHere,
        FocusElsewhere,
        AnotherAppGrabs,
        TheGrabEnds,
        AnotherAppReplays,
    }

    const STEPS: [Step; 10] = [
        Step::Press(K),
        Step::LetGo(K),
        Step::Press(J),
        Step::LetGo(J),
        Step::Repeat,
        Step::FocusHere,
        Step::FocusElsewhere,
        Step::AnotherAppGrabs,
        Step::TheGrabEnds,
        Step::AnotherAppReplays,
    ];

    struct Server {
        detectable: bool,
        now: Timestamp,
        down: Vec<Keycode>,
        focused: bool,
        grabbed: bool,
        replays: bool,
        app: KeyRepeats,
        delivered: Vec<(KeyTime, bool)>,
    }

    impl Server {
        fn new(detectable: bool) -> Self {
            Server {
                detectable,
                now: Timestamp::MAX - 3,
                down: Vec::new(),
                focused: true,
                grabbed: false,
                replays: false,
                app: KeyRepeats::default(),
                delivered: Vec::new(),
            }
        }

        fn app_gets_the_keyboard(&mut self) {
            let down = self.down.clone();
            self.app.keys_are(|key| down.contains(&key));
            self.app.arrived = Some(self.now);
        }

        fn deliver_press(&mut self, key: Keycode, repeat: bool) {
            if self.grabbed || !self.focused {
                return;
            }
            if repeat && !self.detectable {
                self.app.released((key, self.now));
            }
            self.app.pressed((key, self.now));
            self.delivered.push(((key, self.now), repeat));
        }

        fn step(&mut self, step: Step) -> bool {
            self.now = self.now.wrapping_add(1);
            match step {
                Step::Press(key) if !self.down.contains(&key) => {
                    self.down.push(key);
                    if self.replays && self.focused && !self.grabbed {
                        self.app_gets_the_keyboard();
                    }
                    self.deliver_press(key, false);
                }
                Step::LetGo(key) if self.down.contains(&key) => {
                    self.down.retain(|held| *held != key);
                    if self.focused && !self.grabbed {
                        self.app.released((key, self.now));
                    }
                }
                Step::Repeat if !self.down.is_empty() => {
                    let key = self.down[self.down.len() - 1];
                    self.deliver_press(key, true);
                }
                Step::FocusHere if !self.focused => {
                    self.focused = true;
                    if !self.grabbed {
                        self.app_gets_the_keyboard();
                    }
                }
                Step::FocusElsewhere if self.focused => self.focused = false,
                Step::AnotherAppGrabs if !self.grabbed => self.grabbed = true,
                Step::TheGrabEnds if self.grabbed => {
                    self.grabbed = false;
                    if self.focused {
                        self.app_gets_the_keyboard();
                    }
                }
                Step::AnotherAppReplays if !self.replays => self.replays = true,
                _ => return false,
            }
            true
        }
    }

    #[test]
    fn repeats_and_only_repeats_are_marked_whoever_else_takes_the_keys() {
        const DEPTH: u32 = 6;
        let mut marked = [0, 0];
        for order in 0..STEPS.len().pow(DEPTH) {
            let steps = (0..DEPTH).map(|at| STEPS[order / STEPS.len().pow(at) % STEPS.len()]);
            for detectable in [true, false] {
                let mut server = Server::new(detectable);
                if !steps.clone().all(|step| server.step(step)) {
                    continue;
                }
                for (press, repeat) in &server.delivered {
                    let steps: Vec<Step> = steps.clone().collect();
                    assert_eq!(server.app.marked(*press), *repeat, "{detectable} {steps:?}");
                    marked[usize::from(detectable)] += usize::from(*repeat);
                }
            }
        }
        assert!(marked.iter().all(|repeats| *repeats > 0));
    }

    #[test]
    fn the_servers_key_list_is_read_for_every_code_a_program_can_send() {
        for held in 0..=Keycode::MAX {
            let mut keys = [0; 31];
            if held >= 8 {
                keys[usize::from(held / 8) - 1] = 1 << (held % 8);
            }
            let mut repeats = KeyRepeats::default();
            for sent in 0..=Keycode::MAX {
                repeats.pressed((sent, 1));
            }
            repeats.observe(&Event::KeymapNotify(KeymapNotifyEvent {
                keys,
                ..Default::default()
            }));
            let left: Vec<Keycode> = repeats.down.iter().copied().collect();
            assert_eq!(left, if held >= 8 { vec![held] } else { vec![] });
        }
    }

    #[test]
    fn a_key_pressed_as_another_is_let_go_is_no_repeat() {
        let mut repeats = KeyRepeats::default();
        repeats.pressed((J, 1));
        repeats.released((J, 5));
        repeats.pressed((K, 5));
        assert!(!repeats.marked((K, 5)));
    }

    #[test]
    fn a_key_held_for_an_hour_remembers_only_its_latest_repeats() {
        let mut repeats = KeyRepeats::default();
        repeats.pressed((K, 0));
        let hour = 60 * 60 * 25;
        for time in 1..=hour {
            repeats.pressed((K, time));
            assert!(repeats.marked((K, time)));
            repeats.forget_dispatched();
        }
        assert_eq!(repeats.repeats.len(), REMEMBERED);
    }

    #[test]
    fn repeats_that_pile_up_while_nothing_is_dispatched_stay_repeats() {
        let mut repeats = KeyRepeats::default();
        let piled_up = 1..=4 * REMEMBERED as Timestamp;
        repeats.pressed((K, 0));
        for time in piled_up.clone() {
            repeats.pressed((K, time));
        }
        assert!(piled_up.clone().all(|time| repeats.marked((K, time))));
        repeats.forget_dispatched();
        assert!(!repeats.marked((K, 1)));
        let mut still_at_the_input_method = piled_up.rev().take(100);
        assert!(still_at_the_input_method.all(|time| repeats.marked((K, time))));
    }
}
