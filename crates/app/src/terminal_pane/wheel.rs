use gpui::{Pixels, Point, ScrollDelta, ScrollEvent, TouchPhase, px};
use omegaterm_engine::contract::input::WheelDirection;
use omegaterm_engine::contract::shells::Platform;

const LINES_PER_MAC_NOTCH: f32 = 3.0;
const SMALLEST_MAC_NOTCH: f32 = 1.0;
const WINDOWS_LINES_PER_REPORT: f32 = 3.0;
const WINDOWS_LINES_FOR_A_PAGE: f32 = 4_294_967_296.0;
const MORE_LINES_THAN_WINDOWS_OFFERS: f32 = 1_000_000.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WheelTarget {
    History { at_top: bool, at_bottom: bool },
    FullScreenProgram,
    ProgramWithMouse,
}

impl WheelTarget {
    fn reverses_at_edge(self, waiting: f32, movement: f32) -> bool {
        let Self::History { at_top, at_bottom } = self else {
            return false;
        };
        let leaves_top = at_top && waiting > 0.0 && movement < 0.0;
        let leaves_bottom = at_bottom && waiting < 0.0 && movement > 0.0;
        leaves_top || leaves_bottom
    }
}

#[derive(Clone, Copy, Debug)]
pub struct WheelSurroundings {
    pub target: WheelTarget,
    pub platform: Platform,
    pub line_height: Pixels,
    pub visible_rows: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WheelSteps {
    pub direction: WheelDirection,
    pub count: usize,
}

#[derive(Default)]
pub struct Wheel {
    waiting_steps: f32,
}

impl Wheel {
    pub fn turn(
        &mut self,
        event: &ScrollEvent,
        surroundings: WheelSurroundings,
    ) -> Option<WheelSteps> {
        let movement = surroundings.steps_of(event);
        let reverses = surroundings
            .target
            .reverses_at_edge(self.waiting_steps, movement);
        let starts_fresh = event.touch_phase == TouchPhase::Started || reverses;
        if starts_fresh {
            self.waiting_steps = 0.0;
        }
        self.waiting_steps += movement;
        self.take_whole_steps()
    }

    fn take_whole_steps(&mut self) -> Option<WheelSteps> {
        let count = usize::from(px(self.waiting_steps.abs().floor()));
        let direction = direction_of(self.waiting_steps);
        self.waiting_steps = self.waiting_steps.fract();
        (count > 0).then_some(WheelSteps { direction, count })
    }
}

impl WheelSurroundings {
    fn steps_of(&self, event: &ScrollEvent) -> f32 {
        match event.delta {
            ScrollDelta::Pixels(delta) => delta.y / self.line_height,
            ScrollDelta::Lines(delta) => {
                self.steps_for_notches(turned_lines(delta, event.modifiers.shift))
            }
        }
    }

    fn steps_for_notches(&self, turned: f32) -> f32 {
        match self.platform {
            Platform::Mac => lines_for_mac_notches(turned),
            Platform::Windows => self.steps_for_windows_notches(turned),
        }
    }

    fn steps_for_windows_notches(&self, turned: f32) -> f32 {
        let lines = self.lines_for_windows_notches(turned);
        match self.target {
            WheelTarget::History { .. } | WheelTarget::FullScreenProgram => lines,
            WheelTarget::ProgramWithMouse => lines / WINDOWS_LINES_PER_REPORT,
        }
    }

    fn lines_for_windows_notches(&self, turned: f32) -> f32 {
        let moves_by_pages = turned.abs() > MORE_LINES_THAN_WINDOWS_OFFERS;
        if moves_by_pages {
            return turned / WINDOWS_LINES_FOR_A_PAGE * f32::from(self.visible_rows);
        }
        turned
    }
}

fn direction_of(steps: f32) -> WheelDirection {
    if steps > 0.0 {
        return WheelDirection::Up;
    }
    WheelDirection::Down
}

fn turned_lines(delta: Point<f32>, is_shift_held: bool) -> f32 {
    let is_turned_sideways_by_shift = is_shift_held && delta.y == 0.0;
    if is_turned_sideways_by_shift {
        return delta.x;
    }
    delta.y
}

pub fn lines_for_mac_notches(turned: f32) -> f32 {
    if turned == 0.0 {
        return 0.0;
    }
    // macOS reports a slow notch of a mouse wheel as 0.1 lines, and more the faster the wheel turns.
    turned.abs().max(SMALLEST_MAC_NOTCH).copysign(turned) * LINES_PER_MAC_NOTCH
}
