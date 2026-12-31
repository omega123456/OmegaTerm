use gpui::{Modifiers, ScrollDelta, ScrollEvent, TouchPhase, point, px};
use omegaterm_app::terminal_pane::wheel::{Wheel, WheelSteps, WheelSurroundings, WheelTarget};
use omegaterm_engine::contract::input::WheelDirection;
use omegaterm_engine::contract::shells::Platform;

const LINE_HEIGHT: f32 = 18.0;
const VISIBLE_ROWS: u16 = 40;
const WINDOWS_SENDS_FOR_A_PAGE: f32 = 4_294_967_295.0;
const BOTH_SYSTEMS: [Platform; 2] = [Platform::Mac, Platform::Windows];

struct WheelTester {
    wheel: Wheel,
    platform: Platform,
    target: WheelTarget,
}

impl WheelTester {
    fn on(platform: Platform) -> Self {
        Self {
            wheel: Wheel::default(),
            platform,
            target: WheelTarget::History {
                at_top: false,
                at_bottom: false,
            },
        }
    }

    fn over_a_program_with_mouse(platform: Platform) -> Self {
        Self {
            target: WheelTarget::ProgramWithMouse,
            ..Self::on(platform)
        }
    }

    fn take(&mut self, event: &ScrollEvent) -> Option<WheelSteps> {
        let surroundings = WheelSurroundings {
            target: self.target,
            platform: self.platform,
            line_height: px(LINE_HEIGHT),
            visible_rows: VISIBLE_ROWS,
        };
        self.wheel.turn(event, surroundings)
    }

    fn turn(&mut self, lines: f32) -> Option<WheelSteps> {
        self.take(&event_with(ScrollDelta::Lines(point(0.0, lines))))
    }

    fn swipe(&mut self, distance: f32) -> Option<WheelSteps> {
        self.take(&swipe_of(distance))
    }
}

fn event_with(delta: ScrollDelta) -> ScrollEvent {
    ScrollEvent {
        delta,
        ..ScrollEvent::default()
    }
}

fn swipe_of(distance: f32) -> ScrollEvent {
    event_with(ScrollDelta::Pixels(point(px(0.0), px(distance))))
}

const fn up(count: usize) -> Option<WheelSteps> {
    Some(WheelSteps {
        direction: WheelDirection::Up,
        count,
    })
}

const fn down(count: usize) -> Option<WheelSteps> {
    Some(WheelSteps {
        direction: WheelDirection::Down,
        count,
    })
}

#[test]
fn the_slowest_notch_on_a_mac_moves_three_lines() {
    let mut tester = WheelTester::on(Platform::Mac);

    assert_eq!(tester.turn(0.1), up(3));
    assert_eq!(tester.turn(-0.1), down(3));
    assert_eq!(tester.turn(1.0), up(3));
    assert_eq!(tester.turn(0.0), None);
}

#[test]
fn a_fast_turn_on_a_mac_keeps_every_step() {
    let mut tester = WheelTester::on(Platform::Mac);

    assert_eq!(tester.turn(7.0), up(21));
    assert_eq!(tester.turn(-2.5), down(7));
    assert_eq!(tester.turn(-1.5), down(5));
}

#[test]
fn a_notch_on_windows_moves_as_many_lines_as_the_system_says() {
    let mut tester = WheelTester::on(Platform::Windows);

    assert_eq!(tester.turn(3.0), up(3));
    assert_eq!(tester.turn(-1.0), down(1));
    assert_eq!(tester.turn(10.0), up(10));
}

#[test]
fn parts_of_a_notch_on_windows_add_up() {
    let mut tester = WheelTester::on(Platform::Windows);

    let quarters = [0.75; 4].map(|quarter| tester.turn(quarter));

    assert_eq!(quarters, [None, up(1), up(1), up(1)]);
}

#[test]
fn a_notch_on_windows_moves_a_page_when_the_system_says_so() {
    let mut tester = WheelTester::on(Platform::Windows);

    assert_eq!(tester.turn(WINDOWS_SENDS_FOR_A_PAGE), up(40));
    assert_eq!(tester.turn(-WINDOWS_SENDS_FOR_A_PAGE / 2.0), down(20));
}

#[test]
fn a_trackpad_moves_the_text_as_far_as_the_fingers() {
    for platform in BOTH_SYSTEMS {
        let mut tester = WheelTester::on(platform);
        let small_moves = 1_000;

        let moved: usize = (0..small_moves)
            .filter_map(|_| tester.swipe(4.5))
            .map(|steps| steps.count)
            .sum();

        assert_eq!(moved, 250);
        assert_eq!(tester.swipe(-LINE_HEIGHT * 2.0), down(2));
    }
}

#[test]
fn a_program_with_a_mouse_gets_a_report_for_each_line_of_a_swipe() {
    for platform in BOTH_SYSTEMS {
        let mut tester = WheelTester::over_a_program_with_mouse(platform);

        assert_eq!(tester.swipe(LINE_HEIGHT * 5.0), up(5));
    }
}

#[test]
fn a_program_with_a_mouse_gets_as_many_reports_for_a_notch_as_elsewhere_on_that_system() {
    let mut on_mac = WheelTester::over_a_program_with_mouse(Platform::Mac);
    let mut on_windows = WheelTester::over_a_program_with_mouse(Platform::Windows);

    assert_eq!(on_mac.turn(0.1), up(3));
    assert_eq!(on_windows.turn(3.0), up(1));
    assert_eq!(on_windows.turn(6.0), up(2));
}

#[test]
fn a_new_touch_forgets_the_rest_of_the_last_one() {
    let mut tester = WheelTester::on(Platform::Mac);
    assert_eq!(tester.swipe(LINE_HEIGHT - 1.0), None);

    let new_touch = ScrollEvent {
        touch_phase: TouchPhase::Started,
        ..swipe_of(1.0)
    };

    assert_eq!(tester.take(&new_touch), None);
    assert_eq!(tester.swipe(LINE_HEIGHT - 1.0), up(1));
}

#[test]
fn a_wheel_that_the_system_turns_sideways_for_shift_still_scrolls() {
    for (platform, notch) in [(Platform::Mac, 1.0), (Platform::Windows, 3.0)] {
        let mut tester = WheelTester::on(platform);
        let sideways = event_with(ScrollDelta::Lines(point(notch, 0.0)));
        let with_shift = ScrollEvent {
            modifiers: Modifiers::shift(),
            ..sideways.clone()
        };

        assert_eq!(tester.take(&sideways), None);
        assert_eq!(tester.take(&with_shift), up(3));
    }
}
