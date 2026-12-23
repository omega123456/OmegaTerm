use std::time::Duration;

use gpui::{Modifiers, MouseButton, MouseDownEvent, TestAppContext, point, px};
use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::requests::{
    PaneRequest, ScrollMove, SelectionRequest, SelectionUnit,
};
use omegaterm_engine::contract::settings::{LookSettings, Settings};
use omegaterm_engine::contract::snapshot::{GridPoint, TextArea};

use super::pane_tester::{PaneTester, output_point, pressed};
use super::snapshots::{output, output_and_command_line};

const LONGER_THAN_ONE_EDGE_SCROLL: Duration = Duration::from_millis(50);

fn start(point: GridPoint, unit: SelectionUnit) -> PaneRequest {
    PaneRequest::Select(SelectionRequest::Start { point, unit })
}

fn extend_to(point: GridPoint) -> PaneRequest {
    PaneRequest::Select(SelectionRequest::ExtendTo(point))
}

fn drag(tester: &mut PaneTester) {
    let first = tester.cell(0, 2);
    let last = tester.cell(1, 4);
    tester.press_mouse(pressed(MouseButton::Left, first));
    tester.move_mouse(last, Modifiers::none());
    tester.release_mouse(MouseButton::Left, last);
}

fn requests_of_a_drag() -> [PaneRequest; 3] {
    [
        start(output_point(0, 2), SelectionUnit::Character),
        extend_to(output_point(1, 4)),
        PaneRequest::CopySelection,
    ]
}

fn tester_with_text(settings: Settings, cx: &mut TestAppContext) -> PaneTester {
    let mut tester = PaneTester::open_with(settings, cx);
    tester.show(output(&["first line", "second line"]));
    tester.take_requests();
    tester
}

#[gpui::test]
fn dragging_selects_and_copies(cx: &mut TestAppContext) {
    let mut tester = tester_with_text(Settings::default(), cx);

    drag(&mut tester);

    assert_eq!(tester.take_requests(), requests_of_a_drag());
}

#[gpui::test]
fn dragging_only_selects_when_copying_is_switched_off(cx: &mut TestAppContext) {
    let mut settings = Settings::default();
    settings.mouse.copy_on_select = false;
    let mut tester = tester_with_text(settings, cx);

    drag(&mut tester);

    let requests = tester.take_requests();
    assert!(!requests.contains(&PaneRequest::CopySelection));
    assert_eq!(requests.last(), Some(&extend_to(output_point(1, 4))));
}

#[gpui::test]
fn two_clicks_select_a_word_and_three_a_line(cx: &mut TestAppContext) {
    let mut tester = tester_with_text(Settings::default(), cx);
    let position = tester.cell(1, 3);

    for (click_count, unit) in [(2, SelectionUnit::Word), (3, SelectionUnit::Line)] {
        tester.press_mouse(MouseDownEvent {
            click_count,
            ..pressed(MouseButton::Left, position)
        });
        tester.release_mouse(MouseButton::Left, position);

        assert_eq!(
            tester.take_requests(),
            [start(output_point(1, 3), unit), PaneRequest::CopySelection]
        );
    }
}

#[gpui::test]
fn one_click_removes_the_selection_and_copies_nothing(cx: &mut TestAppContext) {
    let mut tester = tester_with_text(Settings::default(), cx);
    let position = tester.cell(1, 3);

    tester.press_mouse(pressed(MouseButton::Left, position));
    tester.release_mouse(MouseButton::Left, position);

    let requests = tester.take_requests();
    assert_eq!(
        requests.last(),
        Some(&PaneRequest::Select(SelectionRequest::Clear))
    );
    assert!(!requests.contains(&PaneRequest::CopySelection));
}

#[gpui::test]
fn the_command_line_below_the_output_can_be_selected(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    tester.show(output_and_command_line(&["output"], "git status"));
    tester.take_requests();
    let position = tester.cell(1, 4);

    tester.press_mouse(pressed(MouseButton::Left, position));

    let place = GridPoint {
        area: TextArea::CommandLine,
        visible_row: 0,
        column: 4,
    };
    assert_eq!(
        tester.take_requests(),
        [start(place, SelectionUnit::Character)]
    );
}

#[gpui::test]
fn dragging_above_the_text_keeps_scrolling_until_the_button_is_released(cx: &mut TestAppContext) {
    let mut tester = tester_with_text(Settings::default(), cx);
    let first = tester.cell(1, 3);
    let above = point(first.x, px(0.0));
    let scrolls = |tester: &PaneTester| {
        let up = PaneRequest::Scroll(ScrollMove::LinesUp(1));
        tester.take_requests().contains(&up)
    };

    tester.press_mouse(pressed(MouseButton::Left, first));
    tester.move_mouse(above, Modifiers::none());
    for _ in 0..2 {
        tester
            .cx
            .executor()
            .advance_clock(LONGER_THAN_ONE_EDGE_SCROLL);
        assert!(scrolls(&tester));
    }

    tester.release_mouse(MouseButton::Left, above);
    tester.take_requests();
    tester
        .cx
        .executor()
        .advance_clock(LONGER_THAN_ONE_EDGE_SCROLL);
    assert!(!scrolls(&tester));
}

#[gpui::test]
fn copied_text_reaches_the_clipboard(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);

    tester.receive(PaneEvent::SelectionCopied("copied text".into()));

    let clipboard = tester.cx.read_from_clipboard().unwrap();
    assert_eq!(clipboard.text().as_deref(), Some("copied text"));
}

#[gpui::test]
fn dragging_selects_the_cells_under_the_pointer_at_every_zoom(cx: &mut TestAppContext) {
    let mut tester = tester_with_text(Settings::default(), cx);
    for app_zoom in LookSettings::APP_ZOOM_STEPS {
        let mut settings = Settings::default();
        settings.look.app_zoom = app_zoom;
        tester.use_settings(&settings);
        tester.take_requests();

        drag(&mut tester);

        assert_eq!(tester.take_requests(), requests_of_a_drag());
    }
}
