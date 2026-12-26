use std::collections::VecDeque;

use x11rb::protocol::xproto::{KeyPressEvent, Keycode, Timestamp};

const REMEMBERED: usize = 256;

type KeyTime = (Keycode, Timestamp);

#[derive(Default)]
pub(crate) struct KeyRepeats {
    released: Option<KeyTime>,
    repeats: VecDeque<KeyTime>,
}

fn key_time(event: &KeyPressEvent) -> KeyTime {
    (event.detail, event.time)
}

impl KeyRepeats {
    pub(crate) fn released(&mut self, event: &KeyPressEvent) {
        self.released = Some(key_time(event));
    }

    pub(crate) fn pressed(&mut self, event: &KeyPressEvent) {
        let press = key_time(event);
        if self.released.take() == Some(press) {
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
    use super::{KeyPressEvent, KeyRepeats, Keycode, REMEMBERED, Timestamp};

    const K: Keycode = 45;
    const J: Keycode = 44;

    fn key(detail: Keycode, time: Timestamp) -> KeyPressEvent {
        KeyPressEvent {
            detail,
            time,
            ..Default::default()
        }
    }

    #[derive(Clone, Copy, Debug)]
    enum Hand {
        Press(Keycode),
        LetGo(Keycode),
        Wait,
    }

    fn server_events(hands: &[Hand]) -> Vec<(KeyPressEvent, Option<bool>)> {
        let mut events = Vec::new();
        let mut down: Vec<Keycode> = Vec::new();
        for (step, hand) in hands.iter().enumerate() {
            let now = (Timestamp::MAX - 2).wrapping_add(step as Timestamp);
            match *hand {
                Hand::Press(code) if !down.contains(&code) => {
                    down.push(code);
                    events.push((key(code, now), Some(false)));
                }
                Hand::LetGo(code) if down.contains(&code) => {
                    down.retain(|held| *held != code);
                    events.push((key(code, now), None));
                }
                Hand::Wait => {
                    if let Some(code) = down.last() {
                        events.push((key(*code, now), None));
                        events.push((key(*code, now), Some(true)));
                    }
                }
                _ => {}
            }
        }
        events
    }

    #[test]
    fn every_order_of_two_keys_marks_the_repeats_and_nothing_else() {
        let hands = [
            Hand::Press(K),
            Hand::LetGo(K),
            Hand::Press(J),
            Hand::LetGo(J),
            Hand::Wait,
        ];
        const STEPS: u32 = 7;
        let mut marked = 0;
        for order in 0..hands.len().pow(STEPS) {
            let order: Vec<Hand> = (0..STEPS)
                .map(|step| hands[order / hands.len().pow(step) % hands.len()])
                .collect();
            let events = server_events(&order);
            let mut repeats = KeyRepeats::default();
            for (event, press) in &events {
                match press {
                    Some(_) => repeats.pressed(event),
                    None => repeats.released(event),
                }
            }
            for (event, press) in &events {
                if let Some(repeat) = press {
                    assert_eq!(repeats.is_repeat(event), *repeat, "{order:?} {event:?}");
                    marked += usize::from(*repeat);
                }
            }
        }
        assert!(marked > 0);
    }

    #[test]
    fn a_key_pressed_as_another_is_let_go_is_no_repeat() {
        let mut repeats = KeyRepeats::default();
        repeats.pressed(&key(J, 1));
        repeats.released(&key(J, 5));
        repeats.pressed(&key(K, 5));
        assert!(!repeats.is_repeat(&key(K, 5)));
    }

    #[test]
    fn a_key_held_for_an_hour_remembers_only_its_latest_repeats() {
        let mut repeats = KeyRepeats::default();
        repeats.pressed(&key(K, 0));
        let hour = 60 * 60 * 25;
        for time in 1..=hour {
            repeats.released(&key(K, time));
            repeats.pressed(&key(K, time));
            assert!(repeats.is_repeat(&key(K, time)));
            repeats.forget_dispatched();
        }
        assert_eq!(repeats.repeats.len(), REMEMBERED);
    }

    #[test]
    fn repeats_that_pile_up_while_nothing_is_dispatched_stay_repeats() {
        let mut repeats = KeyRepeats::default();
        let piled_up = 1..=4 * REMEMBERED as Timestamp;
        for time in piled_up.clone() {
            repeats.released(&key(K, time));
            repeats.pressed(&key(K, time));
        }
        assert!(
            piled_up
                .clone()
                .all(|time| repeats.is_repeat(&key(K, time)))
        );
        repeats.forget_dispatched();
        assert!(!repeats.is_repeat(&key(K, 1)));
        let still_at_the_input_method = piled_up.rev().take(100);
        assert!(
            still_at_the_input_method
                .into_iter()
                .all(|time| repeats.is_repeat(&key(K, time)))
        );
    }
}
