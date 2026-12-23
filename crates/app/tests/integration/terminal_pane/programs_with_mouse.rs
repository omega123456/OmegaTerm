use gpui::{Modifiers, MouseButton as Button, MouseDownEvent, TestAppContext};
use omegaterm_engine::contract::input::{
    Modifiers as HeldKeys, MouseAction, MouseButton, MouseInput, WheelDirection, WheelTurn,
};
use omegaterm_engine::contract::requests::{
    PaneRequest, ScrollMove, SelectionRequest, SelectionUnit,
};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::snapshot::{GridPoint, MouseReporting, PaneSnapshot, ProgramModes};

use super::pane_tester::{ONE_USUAL_NOTCH, PaneTester, output_point, pressed};
use super::snapshots::output;

const REPORTS_FOR_ONE_NOTCH: usize = match Platform::current() {
    Platform::Mac => 3,
    Platform::Windows => 1,
};

fn program_with(mouse: MouseReporting) -> PaneSnapshot {
    let mut snapshot = output(&["a program", "with a mouse"]);
    snapshot.modes = ProgramModes {
        mouse,
        ..ProgramModes::default()
    };
    snapshot
}

fn tester_with(mouse: MouseReporting, cx: &mut TestAppContext) -> PaneTester {
    let mut tester = PaneTester::open(cx);
    tester.start_program();
    tester.show(program_with(mouse));
    tester.take_requests();
    tester
}

fn told(action: MouseAction, point: GridPoint) -> PaneRequest {
    PaneRequest::UseMouse(MouseInput {
        action,
        point,
        modifiers: HeldKeys::default(),
    })
}

#[gpui::test]
fn a_program_gets_presses_drags_and_releases(cx: &mut TestAppContext) {
    let mut tester = tester_with(MouseReporting::ClicksAndDrags, cx);
    let first = tester.cell(0, 1);
    let last = tester.cell(1, 5);

    tester.press_mouse(pressed(Button::Left, first));
    tester.move_mouse(last, Modifiers::none());
    tester.release_mouse(Button::Left, last);

    assert_eq!(
        tester.take_requests(),
        [
            told(MouseAction::Press(MouseButton::Left), output_point(0, 1)),
            told(MouseAction::Drag(MouseButton::Left), output_point(1, 5)),
            told(MouseAction::Release(MouseButton::Left), output_point(1, 5)),
        ]
    );
}

#[gpui::test]
fn a_program_gets_the_other_buttons_too(cx: &mut TestAppContext) {
    let mut tester = tester_with(MouseReporting::Clicks, cx);
    let position = tester.cell(0, 1);

    for (button, expected) in [
        (Button::Right, MouseButton::Right),
        (Button::Middle, MouseButton::Middle),
    ] {
        tester.press_mouse(pressed(button, position));
        tester.release_mouse(button, position);

        assert_eq!(
            tester.take_requests(),
            [
                told(MouseAction::Press(expected), output_point(0, 1)),
                told(MouseAction::Release(expected), output_point(0, 1)),
            ]
        );
    }
    assert!(tester.take_messages().is_empty());
}

#[gpui::test]
fn shift_selects_text_in_a_program_that_uses_the_mouse(cx: &mut TestAppContext) {
    let mut tester = tester_with(MouseReporting::Clicks, cx);
    let position = tester.cell(1, 5);

    tester.press_mouse(MouseDownEvent {
        modifiers: Modifiers::shift(),
        ..pressed(Button::Left, position)
    });

    let start = SelectionRequest::Start {
        point: output_point(1, 5),
        unit: SelectionUnit::Character,
    };
    assert_eq!(tester.take_requests(), [PaneRequest::Select(start)]);
}

#[gpui::test]
fn only_a_program_that_wants_every_move_gets_them(cx: &mut TestAppContext) {
    let mut tester = tester_with(MouseReporting::ClicksAndDrags, cx);
    let place = tester.cell(1, 2);
    tester.move_mouse(place, Modifiers::none());
    assert!(tester.take_requests().is_empty());

    tester.show(program_with(MouseReporting::Everything));
    let next_place = tester.cell(1, 3);
    tester.move_mouse(next_place, Modifiers::none());
    tester.move_mouse(next_place, Modifiers::none());

    assert_eq!(
        tester.take_requests(),
        [told(MouseAction::Move, output_point(1, 3))]
    );
}

fn turned(direction: WheelDirection, steps: usize) -> PaneRequest {
    PaneRequest::TurnWheel(WheelTurn {
        direction,
        steps,
        point: output_point(0, 0),
        modifiers: HeldKeys::default(),
    })
}

fn program_that_fills_the_screen() -> PaneSnapshot {
    let mut full_screen = program_with(MouseReporting::Off);
    full_screen.modes.has_alternate_screen = true;
    full_screen
}

#[gpui::test]
fn a_program_gets_every_line_of_a_swipe_at_once(cx: &mut TestAppContext) {
    let mut tester = tester_with(MouseReporting::Clicks, cx);
    for program in [
        program_with(MouseReporting::Clicks),
        program_that_fills_the_screen(),
    ] {
        tester.show(program);
        tester.swipe_by_lines(5.0, Modifiers::none());
        tester.swipe_by_lines(-0.5, Modifiers::none());
        tester.swipe_by_lines(-0.5, Modifiers::none());

        assert_eq!(
            tester.take_requests(),
            [
                turned(WheelDirection::Up, 5),
                turned(WheelDirection::Down, 1),
            ]
        );
    }
}

#[gpui::test]
fn a_wheel_notch_reaches_programs_in_one_go(cx: &mut TestAppContext) {
    let mut tester = tester_with(MouseReporting::Clicks, cx);
    tester.turn_wheel(ONE_USUAL_NOTCH, Modifiers::none());
    let reports = turned(WheelDirection::Up, REPORTS_FOR_ONE_NOTCH);
    assert_eq!(tester.take_requests(), [reports]);

    tester.show(program_that_fills_the_screen());
    tester.turn_wheel(-ONE_USUAL_NOTCH, Modifiers::none());
    assert_eq!(tester.take_requests(), [turned(WheelDirection::Down, 3)]);
}

#[gpui::test]
fn shift_keeps_the_wheel_from_the_program(cx: &mut TestAppContext) {
    let mut tester = tester_with(MouseReporting::Clicks, cx);

    tester.swipe_by_lines(2.0, Modifiers::shift());

    let scrolled = PaneRequest::Scroll(ScrollMove::LinesUp(2));
    assert_eq!(tester.take_requests(), [scrolled]);
}
