use gpui::{IntoElement, MouseButton, Styled, deferred, div, prelude::*};

use crate::msg::{Emit, Msg};

pub(super) struct OverlayCatcher {
    pub(super) emit: Emit,
    pub(super) occludes: bool,
    pub(super) closes_popover: bool,
    pub(super) closes_command_bar: bool,
}

fn count_command_bar_press(closes_command_bar: bool) {
    if closes_command_bar {
        ardia_telemetry::counts::count("command_bar_outside_press_closes");
    }
}

impl OverlayCatcher {
    pub(super) fn render(self) -> impl IntoElement {
        let Self {
            emit,
            occludes,
            closes_popover,
            closes_command_bar,
        } = self;
        let right_emit = emit.clone();
        deferred(
            div()
                .id("overlay-catcher")
                .absolute()
                .inset_0()
                .when(occludes, |this| this.occlude())
                .when(!occludes, |this| {
                    this.block_mouse_except_scroll().on_scroll(|event, _, _| {
                        if event.gesture_phase == gpui::ScrollPhase::Began {
                            ardia_telemetry::counts::count("command_bar_swipes_through");
                        }
                    })
                })
                .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    if closes_popover {
                        ardia_telemetry::counts::count("popover_press_closes");
                    }
                    count_command_bar_press(closes_command_bar);
                    emit.send(Msg::CloseOverlays, window, cx);
                })
                .on_mouse_down(MouseButton::Right, move |_, window, cx| {
                    count_command_bar_press(closes_command_bar);
                    right_emit.send(Msg::CloseOverlays, window, cx);
                }),
        )
        .with_priority(1)
    }
}
