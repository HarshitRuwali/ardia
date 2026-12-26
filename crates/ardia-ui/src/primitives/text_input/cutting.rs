use gpui::{Context, Window};

use super::{CutSelected, TextInput};

#[derive(Clone, Copy, Default)]
pub(super) struct ShiftDelete {
    cut: bool,
}

impl ShiftDelete {
    fn takes(&mut self, repeats: bool, cut: impl FnOnce() -> bool) -> bool {
        self.cut = (repeats && self.cut) || cut();
        self.cut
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

    pub(super) fn cut_selected(&mut self, _: &CutSelected, _: &mut Window, cx: &mut Context<Self>) {
        let mut held = self.session.as_ref().map_or_default(|s| s.shift_delete);
        let taken = held.takes(gpui::key_repeats(), || {
            !self.has_completion() && self.cut_selection(cx)
        });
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
    use super::ShiftDelete;

    #[derive(Clone, Copy, Debug)]
    struct Step {
        repeats: bool,
        selected: bool,
    }

    const STEPS: [Step; 4] = [
        Step {
            repeats: false,
            selected: false,
        },
        Step {
            repeats: false,
            selected: true,
        },
        Step {
            repeats: true,
            selected: false,
        },
        Step {
            repeats: true,
            selected: true,
        },
    ];

    #[test]
    fn a_hold_cuts_once_and_then_does_nothing_in_every_order_of_steps() {
        const LENGTH: u32 = 6;
        for plan in 0..STEPS.len().pow(LENGTH) {
            let mut key = ShiftDelete::default();
            let mut done: Vec<Step> = Vec::new();
            for at in 0..LENGTH {
                let step = STEPS[plan / STEPS.len().pow(at) % STEPS.len()];
                let pressed = done.iter().rposition(|step| !step.repeats).unwrap_or(0);
                let already_cut = step.repeats && done[pressed..].iter().any(|step| step.selected);
                let mut cuts = false;
                let taken = key.takes(step.repeats, || {
                    cuts = step.selected;
                    cuts
                });
                done.push(step);
                assert_eq!(cuts, step.selected && !already_cut, "{done:?}");
                assert_eq!(taken, step.selected || already_cut, "{done:?}");
            }
        }
    }
}
