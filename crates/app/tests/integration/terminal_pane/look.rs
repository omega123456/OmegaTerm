use std::sync::Arc;

use gpui::{MouseButton, TestAppContext};
use omegaterm_app::terminal_pane::messages::{PaneLook, PaneMessage};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourPalette};
use omegaterm_engine::contract::requests::PaneRequest;
use omegaterm_engine::contract::settings::{Settings, ThemeName};
use omegaterm_engine::contract::snapshot::{CellColour, CellStyle};
use omegaterm_engine::settings::themes::palette_with_changes;

use super::pane_tester::{PaneTester, pressed};
use super::snapshots::{output, row_of, styled_cells};

fn error_style() -> CellStyle {
    CellStyle {
        foreground: CellColour::Role(ColourRole::FishColorError),
        ..CellStyle::default()
    }
}

#[gpui::test]
fn a_new_pane_tells_its_colours_and_size(cx: &mut TestAppContext) {
    let tester = PaneTester::open(cx);

    let requests = tester.take_requests();

    let colours = PaneRequest::UseColours(Arc::new(ColourPalette::default()));
    assert_eq!(requests.first(), Some(&colours));
    let is_resize = |request: &&PaneRequest| matches!(request, PaneRequest::Resize(_));
    assert_eq!(requests.iter().filter(is_resize).count(), 1);
}

#[gpui::test]
fn a_larger_font_leaves_room_for_fewer_cells(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    tester.take_requests();
    let mut settings = Settings::default();
    settings.look.font_size *= 2.0;

    tester.use_settings(&settings);

    let requests = tester.take_requests();
    let [PaneRequest::Resize(size)] = requests.as_slice() else {
        panic!("one new size is expected, not {requests:?}");
    };
    assert!(size.columns < 80 && size.rows < 24);
}

#[gpui::test]
fn new_colours_reach_the_programs(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    tester.take_requests();
    let paper = Arc::new(palette_with_changes(ThemeName::Paper, []));
    let look = PaneLook {
        settings: Arc::default(),
        palette: Arc::clone(&paper),
    };

    tester.update(|pane, cx| pane.use_look(look, cx));

    assert_eq!(tester.take_requests(), [PaneRequest::UseColours(paper)]);
}

#[gpui::test]
fn a_click_while_picking_tells_the_colour_role(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    let mut snapshot = output(&[]);
    snapshot.output_rows = vec![row_of(styled_cells("gti status", error_style()))];
    tester.show(snapshot);
    tester.update(|pane, cx| pane.pick_colours(true, cx));
    tester.take_requests();

    let on_the_word = tester.cell(0, 1);
    let behind_the_text = tester.cell(0, 30);
    tester.press_mouse(pressed(MouseButton::Left, on_the_word));
    tester.press_mouse(pressed(MouseButton::Left, behind_the_text));

    assert_eq!(
        tester.take_messages(),
        [
            PaneMessage::ColourRoleChosen(ColourRole::FishColorError),
            PaneMessage::ColourRoleChosen(ColourRole::Background),
        ]
    );
    assert!(tester.take_requests().is_empty());
}

#[gpui::test]
fn a_colour_chosen_by_a_program_has_no_role(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    let style = CellStyle {
        foreground: CellColour::Exact(Colour::from_hex(0x00ff_8800)),
        ..CellStyle::default()
    };
    let mut snapshot = output(&[]);
    snapshot.output_rows = vec![row_of(styled_cells("orange", style))];
    tester.show(snapshot);
    let on_the_word = tester.cell(0, 1);

    let role = tester.update(|pane, _cx| pane.colour_role_at(on_the_word));

    assert_eq!(role, None);
}

#[gpui::test]
fn losing_the_window_focus_is_told_once(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    let focus_changes = |tester: &PaneTester| {
        let requests = tester.take_requests().into_iter();
        requests
            .filter(|request| matches!(request, PaneRequest::ChangeFocus { .. }))
            .collect::<Vec<_>>()
    };
    let gained = PaneRequest::ChangeFocus { is_focused: true };
    assert_eq!(focus_changes(&tester), [gained]);

    tester.cx.deactivate_window();
    tester.cx.run_until_parked();

    let lost = PaneRequest::ChangeFocus { is_focused: false };
    assert_eq!(focus_changes(&tester), [lost]);
}

#[gpui::test]
fn the_zoom_multiplies_the_text_size_and_the_padding(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    let mut zoomed = Settings::default();
    zoomed.look.app_zoom = 200;
    let mut enlarged = Settings::default();
    enlarged.look.font_size *= 2.0;
    enlarged.look.pane_padding *= 2;
    tester.use_settings(&enlarged);
    let requests = tester.take_requests();
    let size_when_enlarged = requests.last().cloned();
    tester.use_settings(&Settings::default());
    tester.take_requests();

    tester.use_settings(&zoomed);

    assert!(matches!(size_when_enlarged, Some(PaneRequest::Resize(_))));
    assert_eq!(tester.take_requests().last().cloned(), size_when_enlarged);
}
