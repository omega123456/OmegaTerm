use gpui::{Context, ScrollEvent};
use omegaterm_engine::contract::input::{Modifiers, WheelDirection, WheelTurn};
use omegaterm_engine::contract::requests::{PaneRequest, ScrollMove};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::snapshot::GridPoint;

use super::keys;
use super::pane::TerminalPane;
use super::wheel::{WheelSteps, WheelSurroundings, WheelTarget};

impl TerminalPane {
    pub(super) fn turn_wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let Some(grid) = &self.drawing.grid else {
            return;
        };
        cx.stop_propagation();
        let place = grid.place_at(event.position);
        let held = keys::modifiers(event.modifiers);
        let surroundings = WheelSurroundings {
            target: self.wheel_target(place, held),
            platform: Platform::current(),
            line_height: grid.metrics.height,
            visible_rows: grid.size.rows,
        };
        let Some(steps) = self.wheel.turn(event, surroundings) else {
            return;
        };
        match surroundings.target {
            WheelTarget::History { .. } => {
                self.send(PaneRequest::Scroll(scroll_move(steps)));
                self.show_scrollbar_for_a_moment(cx);
            }
            WheelTarget::FullScreenProgram | WheelTarget::ProgramWithMouse => {
                self.send(PaneRequest::TurnWheel(WheelTurn {
                    direction: steps.direction,
                    steps: steps.count,
                    point: place,
                    modifiers: held,
                }));
            }
        }
    }

    fn wheel_target(&self, place: GridPoint, modifiers: Modifiers) -> WheelTarget {
        if self.goes_to_program(place, modifiers) {
            return WheelTarget::ProgramWithMouse;
        }
        let fills_the_screen = self.snapshot.modes.has_alternate_screen && !modifiers.shift;
        if fills_the_screen {
            return WheelTarget::FullScreenProgram;
        }
        let scroll = self.snapshot.scroll;
        let top = scroll.lines_out_of_sight(self.snapshot.size.rows);
        WheelTarget::History {
            at_top: scroll.lines_below == top,
            at_bottom: scroll.lines_below == 0,
        }
    }
}

const fn scroll_move(steps: WheelSteps) -> ScrollMove {
    match steps.direction {
        WheelDirection::Up => ScrollMove::LinesUp(steps.count),
        WheelDirection::Down => ScrollMove::LinesDown(steps.count),
    }
}
