use gpui::{Modifiers, TestAppContext, point, px, size};
use omegaterm_engine::contract::requests::PaneRequest;
use omegaterm_engine::contract::snapshot::{Completion, CompletionList, PaneSnapshot};

use super::pane_tester::PaneTester;
use super::snapshots::output_and_command_line;

const GAP_AND_BORDER: gpui::Pixels = px(5.0);
const ROWS_OF_THE_WINDOW: usize = 24;

fn with_completions(output_rows: usize, names: &[&str]) -> PaneSnapshot {
    let rows = vec!["output"; output_rows];
    let mut snapshot = output_and_command_line(&rows, "git ch");
    let entries = names.iter().map(|name| Completion {
        text: (*name).into(),
        description: None,
    });
    let list = CompletionList {
        entries: entries.collect(),
        selected: Some(0),
        shared_prefix: "ch".into(),
    };
    snapshot.command_line.as_mut().unwrap().completions = Some(list);
    snapshot
}

fn click_on_list(tester: &mut PaneTester, row: u16, moved_by: gpui::Pixels) {
    let cell = tester.cell(row, 2);
    let position = point(cell.x, cell.y + moved_by);
    tester.take_requests();
    tester.cx.simulate_click(position, Modifiers::none());
    tester.cx.run_until_parked();
}

#[gpui::test]
fn the_list_opens_below_the_line_and_a_click_chooses(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    tester.show(with_completions(1, &["checkout", "cherry", "check"]));

    click_on_list(&mut tester, 3, GAP_AND_BORDER);

    assert_eq!(tester.take_requests(), [PaneRequest::ChooseCompletion(1)]);
}

#[gpui::test]
fn the_list_opens_above_the_line_when_there_is_no_room_below(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    tester.show(with_completions(
        ROWS_OF_THE_WINDOW - 1,
        &["checkout", "cherry", "check"],
    ));

    let row_above_the_count = 21;
    click_on_list(&mut tester, row_above_the_count, -GAP_AND_BORDER);

    assert_eq!(tester.take_requests(), [PaneRequest::ChooseCompletion(2)]);
}

#[gpui::test]
fn the_list_scrolls_to_the_chosen_row(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    let names: Vec<String> = (0..30).map(|number| format!("choice{number}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut snapshot = with_completions(1, &names);
    tester.show(snapshot.clone());
    let list = snapshot.command_line.as_mut().unwrap();
    list.completions.as_mut().unwrap().selected = Some(20);
    tester.show(snapshot);

    let last_visible_row = 9;
    click_on_list(&mut tester, last_visible_row, GAP_AND_BORDER);

    assert_eq!(tester.take_requests(), [PaneRequest::ChooseCompletion(20)]);
}

#[gpui::test]
fn the_list_shows_fewer_rows_when_there_is_little_room(cx: &mut TestAppContext) {
    let mut tester = PaneTester::open(cx);
    let names = ["choice"; 30];
    let small_window = size(px(500.0), px(260.0));
    tester.cx.simulate_resize(small_window);
    let rows_of_the_small_window = 12;
    let rows_above = 5;
    tester.show(with_completions(rows_above, &names));

    let last_row = rows_of_the_small_window - 2;
    click_on_list(&mut tester, last_row, GAP_AND_BORDER);
    assert!(tester.take_requests().is_empty());

    click_on_list(&mut tester, last_row - 1, GAP_AND_BORDER);
    assert_eq!(tester.take_requests(), [PaneRequest::ChooseCompletion(3)]);
}
