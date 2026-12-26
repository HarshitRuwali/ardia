use gpui::{Context, Window};

use super::{CutSelected, TextInput};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum ShiftDelete {
    #[default]
    NothingSelected,
    Refused,
    Cut,
}

impl ShiftDelete {
    fn takes(&mut self, repeats: bool, cut: impl FnOnce() -> Self) -> bool {
        if !repeats {
            *self = Self::NothingSelected;
        }
        if *self != Self::Cut {
            *self = cut().max(*self);
        }
        *self != Self::NothingSelected
    }
}

impl TextInput {
    pub(super) fn cut_selection(&mut self, cx: &mut Context<Self>) -> bool {
        let copied = self.copy_selection(cx);
        if copied {
            self.delete_selection(cx);
        }
        copied
    }

    fn cut_for_shift_delete(&mut self, cx: &mut Context<Self>) -> ShiftDelete {
        if self.has_completion() || self.options.secure || self.selection.is_empty() {
            ShiftDelete::NothingSelected
        } else if self.cut_selection(cx) {
            ShiftDelete::Cut
        } else {
            ShiftDelete::Refused
        }
    }

    pub(super) fn cut_selected(&mut self, _: &CutSelected, _: &mut Window, cx: &mut Context<Self>) {
        let mut held = self.session.as_ref().map_or_default(|s| s.shift_delete);
        let taken = held.takes(gpui::key_repeats(), || self.cut_for_shift_delete(cx));
        if let Some(session) = &mut self.session {
            session.shift_delete = held;
        }
        if !taken {
            cx.propagate();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ShiftDelete::{self, Cut, NothingSelected, Refused};

    #[test]
    fn a_hold_cuts_once_and_never_passes_on_after_a_selection_in_every_order_of_steps() {
        const LENGTH: u32 = 5;
        let steps = [false, true]
            .map(|repeats| [NothingSelected, Refused, Cut].map(|finds| (repeats, finds)))
            .concat();
        for plan in 0..steps.len().pow(LENGTH) {
            let mut key = ShiftDelete::default();
            let mut hold: Vec<ShiftDelete> = Vec::new();
            for at in 0..LENGTH {
                let (repeats, finds) = steps[plan / steps.len().pow(at) % steps.len()];
                if !repeats {
                    hold.clear();
                }
                let already_cut = hold.contains(&Cut);
                hold.push(finds);
                let mut tried = false;
                let taken = key.takes(repeats, || {
                    tried = true;
                    finds
                });
                assert_eq!(tried, !already_cut, "plan {plan}, step {at}: {hold:?}");
                let found = hold.iter().any(|step| *step != NothingSelected);
                assert_eq!(taken, found, "plan {plan}, step {at}: {hold:?}");
            }
        }
    }
}
