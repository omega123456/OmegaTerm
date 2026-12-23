use gpui::{Context, Pixels, ScrollDelta, ScrollEvent, TouchPhase, px};
use omegaterm_engine::contract::input::{Modifiers, MouseAction, MouseInput};
use omegaterm_engine::contract::requests::{PaneRequest, ScrollMove};
use omegaterm_engine::contract::snapshot::GridPoint;

use super::keys;
use super::pane::TerminalPane;

const LINES_PER_PROGRAM_STEP: usize = 3;

#[derive(Default)]
pub struct Wheel {
    distance: Pixels,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct WheelSteps {
    count: usize,
    goes_up: bool,
}

impl Wheel {
    fn turn(&mut self, event: &ScrollEvent, line_height: Pixels) {
        if event.touch_phase == TouchPhase::Started {
            self.distance = px(0.0);
        }
        self.distance += match event.delta {
            ScrollDelta::Pixels(delta) => delta.y,
            ScrollDelta::Lines(delta) => line_height * delta.y,
        };
    }

    fn take_steps(&mut self, step: Pixels) -> WheelSteps {
        let count = usize::from(px(self.distance.abs() / step));
        let goes_up = self.distance > px(0.0);
        self.distance %= step;
        WheelSteps { count, goes_up }
    }
}

impl TerminalPane {
    pub(super) fn turn_wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let line_height = self.drawing.grid.as_ref().map(|grid| grid.metrics.height);
        let place = self.place_at(event.position);
        let (Some(line_height), Some(point)) = (line_height, place) else {
            return;
        };
        cx.stop_propagation();
        self.wheel.turn(event, line_height);
        let modifiers = keys::modifiers(event.modifiers);
        if self.program_takes_wheel(point, modifiers) {
            let steps = self.wheel.take_steps(line_height * LINES_PER_PROGRAM_STEP);
            let turn = MouseInput {
                action: wheel_action(steps),
                point,
                modifiers,
            };
            (0..steps.count).for_each(|_| self.send(PaneRequest::UseMouse(turn)));
            return;
        }
        let steps = self.wheel.take_steps(line_height);
        if steps.count > 0 {
            self.send(PaneRequest::Scroll(lines(steps)));
            self.show_scrollbar_for_a_moment(cx);
        }
    }

    fn program_takes_wheel(&self, place: GridPoint, modifiers: Modifiers) -> bool {
        let fills_the_screen = self.snapshot.modes.has_alternate_screen && !modifiers.shift;
        fills_the_screen || self.goes_to_program(place, modifiers)
    }
}

const fn wheel_action(steps: WheelSteps) -> MouseAction {
    if steps.goes_up {
        return MouseAction::ScrollUp;
    }
    MouseAction::ScrollDown
}

const fn lines(steps: WheelSteps) -> ScrollMove {
    if steps.goes_up {
        return ScrollMove::LinesUp(steps.count);
    }
    ScrollMove::LinesDown(steps.count)
}
