use gpui::{
    CursorStyle, Modifiers, MouseButton, MouseDownEvent, Pixels, Point, TestAppContext, point, px,
};
use omegaterm_app::terminal_pane::messages::PaneMessage;
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::Colour;
use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::requests::{PaneRequest, SelectionRequest, SelectionUnit};
use omegaterm_engine::contract::snapshot::{
    CellColour, CellRange, CellStyle, Link, LinkTarget, MouseReporting, PaneSnapshot, ProgramModes,
};

use super::pane_tester::{PaneTester, output_point, pressed};
use super::snapshots::{output, row_of, styled_cells};

const INSIDE_THE_LEFT_PADDING: Pixels = px(2.0);
const WORD: u16 = 1;
const SPACE_BETWEEN_WORDS: u16 = 3;
const SECOND_WORD: u16 = 6;
const BEHIND_THE_TEXT: u16 = 30;
const ADDRESS: &str = "https://example.com";

fn coloured(text: &str, foreground: CellColour) -> PaneSnapshot {
    let style = CellStyle {
        foreground,
        ..CellStyle::default()
    };
    PaneSnapshot {
        output_rows: vec![row_of(styled_cells(text, style))],
        ..output(&[])
    }
}

fn error_text(text: &str) -> PaneSnapshot {
    coloured(text, CellColour::Role(ColourRole::FishColorError))
}

fn mistyped_command() -> PaneSnapshot {
    error_text("gti status")
}

fn tester_showing(snapshot: PaneSnapshot, cx: &mut TestAppContext) -> PaneTester {
    let mut tester = PaneTester::open(cx);
    tester.show(snapshot);
    tester.take_requests();
    tester
}

fn picking_tester(snapshot: PaneSnapshot, cx: &mut TestAppContext) -> PaneTester {
    let mut tester = tester_showing(snapshot, cx);
    tester.update(|pane, cx| pane.pick_colours(true, cx));
    tester
}

fn style_at(tester: &mut PaneTester, position: Point<Pixels>) -> CursorStyle {
    tester.move_mouse(position, Modifiers::none());
    tester.pointer_style()
}

fn style_over(tester: &mut PaneTester, column: u16) -> CursorStyle {
    let position = tester.cell(0, column);
    style_at(tester, position)
}

fn click(tester: &mut PaneTester, column: u16) {
    let position = tester.cell(0, column);
    tester.press_mouse(pressed(MouseButton::Left, position));
    tester.release_mouse(MouseButton::Left, position);
}

#[gpui::test]
fn the_hand_shows_only_over_words_while_picking(cx: &mut TestAppContext) {
    let mut tester = picking_tester(mistyped_command(), cx);

    let styles = [WORD, SPACE_BETWEEN_WORDS, SECOND_WORD, BEHIND_THE_TEXT]
        .map(|column| style_over(&mut tester, column));

    assert_eq!(
        styles,
        [
            CursorStyle::PointingHand,
            CursorStyle::IBeam,
            CursorStyle::PointingHand,
            CursorStyle::IBeam,
        ]
    );
}

#[gpui::test]
fn the_padding_beside_a_word_belongs_to_the_background(cx: &mut TestAppContext) {
    let mut tester = picking_tester(mistyped_command(), cx);
    let beside_the_word = point(INSIDE_THE_LEFT_PADDING, tester.cell(0, 0).y);

    assert_eq!(style_at(&mut tester, beside_the_word), CursorStyle::IBeam);
    let role = tester.update(|pane, _cx| pane.colour_role_at(beside_the_word));
    assert_eq!(role, Some(ColourRole::Background));
}

#[gpui::test]
fn both_halves_of_a_wide_character_belong_to_the_word(cx: &mut TestAppContext) {
    let mut tester = picking_tester(error_text("漢"), cx);

    for column in 0..2 {
        assert_eq!(style_over(&mut tester, column), CursorStyle::PointingHand);
        let position = tester.cell(0, column);
        let role = tester.update(|pane, _cx| pane.colour_role_at(position));
        assert_eq!(role, Some(ColourRole::FishColorError));
    }
}

#[gpui::test]
fn a_colour_chosen_by_a_program_cannot_be_picked(cx: &mut TestAppContext) {
    let orange = CellColour::Exact(Colour::from_hex(0x00ff_8800));
    let mut tester = picking_tester(coloured("orange", orange), cx);

    assert_eq!(style_over(&mut tester, WORD), CursorStyle::IBeam);
    click(&mut tester, WORD);

    assert!(tester.take_messages().is_empty());
}

#[gpui::test]
fn nothing_is_picked_when_the_look_page_is_closed(cx: &mut TestAppContext) {
    let mut tester = tester_showing(mistyped_command(), cx);

    assert_eq!(style_over(&mut tester, WORD), CursorStyle::IBeam);
    click(&mut tester, WORD);

    assert!(tester.take_messages().is_empty());
}

#[gpui::test]
fn a_plain_click_while_picking_tells_the_colour_role(cx: &mut TestAppContext) {
    let mut tester = picking_tester(mistyped_command(), cx);

    click(&mut tester, WORD);
    click(&mut tester, BEHIND_THE_TEXT);

    assert_eq!(
        tester.take_messages(),
        [
            PaneMessage::ColourRoleChosen(ColourRole::FishColorError),
            PaneMessage::ColourRoleChosen(ColourRole::Background),
        ]
    );
    let requests = tester.take_requests();
    assert!(!requests.contains(&PaneRequest::CopySelection));
}

#[gpui::test]
fn a_drag_while_picking_selects_text_and_picks_nothing(cx: &mut TestAppContext) {
    let mut tester = picking_tester(mistyped_command(), cx);
    let first = tester.cell(0, WORD);
    let last = tester.cell(0, SECOND_WORD);

    tester.press_mouse(pressed(MouseButton::Left, first));
    tester.move_mouse(last, Modifiers::none());
    assert_eq!(tester.pointer_style(), CursorStyle::IBeam);
    tester.release_mouse(MouseButton::Left, last);

    let start = SelectionRequest::Start {
        point: output_point(0, usize::from(WORD)),
        unit: SelectionUnit::Character,
    };
    let extend = SelectionRequest::ExtendTo(output_point(0, usize::from(SECOND_WORD)));
    assert_eq!(
        tester.take_requests(),
        [
            PaneRequest::Select(start),
            PaneRequest::Select(extend),
            PaneRequest::CopySelection,
        ]
    );
    assert!(tester.take_messages().is_empty());
}

#[gpui::test]
fn a_program_that_uses_the_mouse_gets_no_click_while_picking(cx: &mut TestAppContext) {
    let mut snapshot = mistyped_command();
    snapshot.modes = ProgramModes {
        mouse: MouseReporting::ClicksAndDrags,
        ..ProgramModes::default()
    };
    let mut tester = tester_showing(snapshot, cx);
    assert_eq!(style_over(&mut tester, WORD), CursorStyle::Arrow);

    tester.update(|pane, cx| pane.pick_colours(true, cx));

    assert_eq!(style_over(&mut tester, WORD), CursorStyle::PointingHand);
    let behind_the_text = style_over(&mut tester, BEHIND_THE_TEXT);
    assert_eq!(behind_the_text, CursorStyle::IBeam);
    click(&mut tester, WORD);
    let role = PaneMessage::ColourRoleChosen(ColourRole::FishColorError);
    assert_eq!(tester.take_messages(), [role]);
    let reaches_program = |request: &PaneRequest| matches!(request, PaneRequest::UseMouse(_));
    assert!(!tester.take_requests().iter().any(reaches_program));
}

#[gpui::test]
fn a_link_opens_while_picking(cx: &mut TestAppContext) {
    let opening_key = cx.read(Modifiers::secondary_key);
    let mut tester = picking_tester(output(&[ADDRESS]), cx);
    let position = tester.cell(0, WORD);
    let target = LinkTarget::Address(ADDRESS.into());
    tester.move_mouse(position, opening_key);
    tester.receive(PaneEvent::LinkFound(Some(Link {
        range: CellRange {
            first: output_point(0, 0),
            last: output_point(0, ADDRESS.len() - 1),
        },
        target: target.clone(),
    })));
    assert_eq!(tester.pointer_style(), CursorStyle::PointingHand);

    tester.press_mouse(MouseDownEvent {
        modifiers: opening_key,
        ..pressed(MouseButton::Left, position)
    });
    tester.release_mouse(MouseButton::Left, position);

    assert_eq!(tester.take_messages(), [PaneMessage::LinkChosen(target)]);
}
