use gpui::{ClipboardItem, Modifiers, MouseButton, MouseDownEvent, TestAppContext};
use omegaterm_app::terminal_pane::messages::PaneMessage;
use omegaterm_engine::contract::input::{Paste, PasteStyle};
use omegaterm_engine::contract::requests::{PaneRequest, SelectionRequest};
use omegaterm_engine::contract::settings::{RightClick, Settings};
use omegaterm_engine::contract::snapshot::{
    CellRange, GridPoint, PaneSnapshot, ProgramModes, TextArea,
};

use super::pane_tester::{PaneTester, pressed};
use super::snapshots::output;

const ONE_LINE: &str = "cargo test";
const SEVERAL_LINES: &str = "first\nsecond\n";

const fn first_cells() -> CellRange {
    let first = GridPoint {
        area: TextArea::Output,
        visible_row: 0,
        column: 0,
    };
    CellRange {
        first,
        last: GridPoint { column: 8, ..first },
    }
}

fn paste_of(text: &str) -> PaneRequest {
    PaneRequest::Paste(Paste {
        text: text.into(),
        style: PasteStyle::KeepLines,
    })
}

fn copy_elsewhere(tester: &PaneTester, text: &str) {
    let item = ClipboardItem::new_string(text.into());
    tester.cx.write_to_clipboard(item);
}

fn click_right(tester: &mut PaneTester, modifiers: Modifiers) {
    let position = tester.cell(0, 3);
    tester.take_requests();
    tester.press_mouse(MouseDownEvent {
        modifiers,
        ..pressed(MouseButton::Right, position)
    });
    tester.release_mouse(MouseButton::Right, position);
}

#[gpui::test]
fn a_right_click_pastes(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    copy_elsewhere(&tester, ONE_LINE);

    click_right(&mut tester, Modifiers::none());

    assert_eq!(tester.take_requests(), [paste_of(ONE_LINE)]);
    assert!(tester.take_messages().is_empty());
}

#[gpui::test]
fn a_right_click_copies_selected_text_that_was_not_copied_yet(cx: &mut TestAppContext) {
    let mut settings = Settings::default();
    settings.mouse.copy_on_select = false;
    let mut tester = PaneTester::open_with(settings, cx);
    copy_elsewhere(&tester, ONE_LINE);
    tester.show(PaneSnapshot {
        selection: Some(first_cells()),
        ..output(&["selected text"])
    });

    click_right(&mut tester, Modifiers::none());

    assert_eq!(
        tester.take_requests(),
        [
            PaneRequest::CopySelection,
            PaneRequest::Select(SelectionRequest::Clear)
        ]
    );
}

#[gpui::test]
fn a_right_click_asks_for_the_menu_when_set_or_with_shift(cx: &mut TestAppContext) {
    let mut settings = Settings::default();
    let mut tester = PaneTester::open_with(settings.clone(), cx);
    copy_elsewhere(&tester, ONE_LINE);
    let position = tester.cell(0, 3);

    click_right(&mut tester, Modifiers::shift());
    assert_eq!(
        tester.take_messages(),
        [PaneMessage::AsksForMenu { position }]
    );

    settings.mouse.right_click = RightClick::Menu;
    tester.use_settings(&settings);
    click_right(&mut tester, Modifiers::none());
    assert_eq!(
        tester.take_messages(),
        [PaneMessage::AsksForMenu { position }]
    );
    assert!(tester.take_requests().is_empty());
}

#[gpui::test]
fn several_lines_go_to_the_command_line_without_a_question(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    tester.wait_for_command();
    copy_elsewhere(&tester, SEVERAL_LINES);

    click_right(&mut tester, Modifiers::none());

    assert_eq!(tester.take_requests(), [paste_of(SEVERAL_LINES)]);
}

#[gpui::test]
fn several_lines_for_a_running_program_need_an_answer(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    tester.start_program();
    copy_elsewhere(&tester, SEVERAL_LINES);

    click_right(&mut tester, Modifiers::none());

    assert!(tester.take_requests().is_empty());
    let asks = PaneMessage::AsksToPaste {
        text: SEVERAL_LINES.into(),
    };
    assert_eq!(tester.take_messages(), [asks]);

    tester.update(|pane, _cx| pane.paste(SEVERAL_LINES.into(), PasteStyle::OneLine));
    let answered = PaneRequest::Paste(Paste {
        text: SEVERAL_LINES.into(),
        style: PasteStyle::OneLine,
    });
    assert_eq!(tester.take_requests(), [answered]);
}

#[gpui::test]
fn a_program_with_bracketed_paste_gets_several_lines_at_once(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    tester.start_program();
    let mut snapshot = output(&["editor"]);
    snapshot.modes = ProgramModes {
        has_bracketed_paste: true,
        ..ProgramModes::default()
    };
    tester.show(snapshot);
    copy_elsewhere(&tester, SEVERAL_LINES);

    click_right(&mut tester, Modifiers::none());

    assert_eq!(tester.take_requests(), [paste_of(SEVERAL_LINES)]);
}

#[gpui::test]
fn the_paste_question_can_be_switched_off(cx: &mut TestAppContext) {
    let mut settings = Settings::default();
    settings.mouse.warn_before_pasting = false;
    let mut tester = PaneTester::open_with(settings, cx);
    tester.start_program();
    copy_elsewhere(&tester, SEVERAL_LINES);

    click_right(&mut tester, Modifiers::none());

    assert_eq!(tester.take_requests(), [paste_of(SEVERAL_LINES)]);
}

#[gpui::test]
fn one_line_with_a_line_break_at_its_end_needs_no_answer(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    tester.start_program();
    copy_elsewhere(&tester, "one line\r\n");

    click_right(&mut tester, Modifiers::none());

    assert_eq!(tester.take_requests(), [paste_of("one line\r\n")]);
}
