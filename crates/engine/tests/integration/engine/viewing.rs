use std::fs;

use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::input::{
    Modifiers, MouseAction, MouseInput, WheelDirection, WheelTurn,
};
use omegaterm_engine::contract::requests::{
    PaneRequest, ScrollMove, SearchRequest, SelectionRequest, SelectionUnit,
};
use omegaterm_engine::contract::shells::{Platform, ShellId};
use omegaterm_engine::contract::snapshot::{
    FilePosition, GridPoint, Link, LinkTarget, PaneSize, TextArea,
};

use super::pane_tester::{PaneTester, Plan};

const fn on_this_system(windows: &'static str, mac: &'static str) -> &'static str {
    if cfg!(windows) {
        return windows;
    }
    mac
}

fn waiting_pane() -> PaneTester {
    let shell = ShellId::system_default(Platform::current());
    let tester = PaneTester::start(Plan::for_shell(shell));
    tester.wait_for_command_line();
    tester
}

fn pane_with_numbers() -> PaneTester {
    let tester = waiting_pane();
    tester.run(on_this_system("1..100", "seq 100"));
    tester
}

fn output_point(visible_row: usize, column: usize) -> GridPoint {
    GridPoint {
        area: TextArea::Output,
        visible_row,
        column,
    }
}

fn row_of(tester: &PaneTester, text: &str) -> usize {
    tester.output().lines().position(|row| row == text).unwrap()
}

fn copied_text(tester: &PaneTester) -> String {
    let copied = |tester: &PaneTester| -> Vec<String> {
        tester
            .pane_events()
            .into_iter()
            .filter_map(|event| match event {
                PaneEvent::SelectionCopied(text) => Some(text),
                _ => None,
            })
            .collect()
    };
    let copied_before = copied(tester).len();
    tester.ask(PaneRequest::CopySelection);
    tester.wait_until("text is copied", |tester| {
        copied(tester).len() > copied_before
    });
    copied(tester).pop().unwrap()
}

fn link_at(tester: &PaneTester, point: GridPoint) -> Option<Link> {
    let answers = |tester: &PaneTester| -> Vec<Option<Link>> {
        tester
            .pane_events()
            .into_iter()
            .filter_map(|event| match event {
                PaneEvent::LinkFound(link) => Some(link),
                _ => None,
            })
            .collect()
    };
    let answered_before = answers(tester).len();
    tester.ask(PaneRequest::FindLink(point));
    tester.wait_until("the link is answered", |tester| {
        answers(tester).len() > answered_before
    });
    answers(tester).pop().unwrap()
}

#[test]
fn the_newest_output_stays_above_the_command_line() {
    let tester = pane_with_numbers();
    let snapshot = tester.snapshot();
    let command_line = snapshot.command_line.as_ref().unwrap();
    assert_eq!(snapshot.output_rows.len() + command_line.rows.len(), 30);
    assert!(tester.output().ends_with("99\n100\n"));
    assert_eq!(snapshot.scroll.lines_below, 0);
    assert_eq!(snapshot.output_cursor, None);
}

#[test]
fn scrolling_shows_earlier_lines_and_typing_returns() {
    let tester = pane_with_numbers();
    tester.ask(PaneRequest::Scroll(ScrollMove::LinesUp(10)));
    tester.wait_until("older lines are shown", |tester| {
        tester.snapshot().scroll.lines_below == 10
    });
    assert!(tester.output().ends_with("91\n92\n"));
    assert!(tester.command_line().is_empty());

    tester.ask(PaneRequest::Scroll(ScrollMove::ToTop));
    tester.wait_until("the first line is shown", |tester| {
        tester.output().starts_with('~')
    });
    tester.type_text("x");
    tester.wait_until("the newest lines are back", |tester| {
        tester.output().ends_with("99\n100\n") && tester.command_line().contains('x')
    });
}

#[test]
fn new_output_does_not_move_the_lines_being_read() {
    let tester = pane_with_numbers();
    tester.enter(on_this_system(
        "Start-Sleep -Milliseconds 300; 1..50",
        "sleep 0.3; seq 50",
    ));
    tester.wait_until("the command runs", |tester| tester.activity().is_running());
    tester.ask(PaneRequest::Scroll(ScrollMove::ToLinesBelow(40)));
    tester.wait_until("older lines are shown", |tester| {
        tester.snapshot().scroll.lines_below == 40
    });
    let reading = tester.output();
    tester.wait_until("the command has finished", |tester| {
        tester.finished_commands().len() == 2
    });
    tester.wait_for_command_or_scrolled_output();
    assert_eq!(tester.output(), reading);
}

#[test]
fn pages_and_the_wheel_move_through_the_output() {
    let tester = pane_with_numbers();
    let scroll_to = |scroll, lines_below| {
        tester.ask(PaneRequest::Scroll(scroll));
        tester.wait_until("the view has moved", |tester| {
            tester.snapshot().scroll.lines_below == lines_below
        });
    };
    scroll_to(ScrollMove::PageUp, 29);
    scroll_to(ScrollMove::PageUp, 58);
    scroll_to(ScrollMove::PageDown, 29);
    scroll_to(ScrollMove::ToBottom, 0);
    let turn = |action| {
        tester.ask(PaneRequest::UseMouse(MouseInput {
            action,
            point: output_point(3, 3),
            modifiers: Modifiers::default(),
        }));
    };
    turn(MouseAction::ScrollUp);
    turn(MouseAction::ScrollUp);
    turn(MouseAction::ScrollDown);
    tester.wait_until("the wheel has moved the view", |tester| {
        tester.snapshot().scroll.lines_below == 3
    });
    tester.ask(PaneRequest::TurnWheel(WheelTurn {
        direction: WheelDirection::Up,
        steps: 7,
        point: output_point(3, 3),
        modifiers: Modifiers::default(),
    }));
    tester.wait_until("the view has moved by every line of the turn", |tester| {
        tester.snapshot().scroll.lines_below == 10
    });
}

#[test]
fn scrolls_that_arrive_together_all_count() {
    let tester = pane_with_numbers();
    let scrolls = 50;

    for _ in 0..scrolls {
        tester.ask(PaneRequest::Scroll(ScrollMove::LinesUp(1)));
    }

    tester.wait_until("every scroll has moved the view", |tester| {
        tester.snapshot().scroll.lines_below == scrolls
    });
}

#[test]
fn overshooting_the_top_does_not_consume_the_reverse_movement() {
    let tester = pane_with_numbers();
    let screen = tester.snapshot();
    let top = screen.scroll.total_lines - usize::from(screen.size.rows);
    let reverse = 3;

    tester.ask(PaneRequest::Scroll(ScrollMove::LinesUp(usize::MAX)));
    tester.ask(PaneRequest::Scroll(ScrollMove::LinesUp(1)));
    tester.ask(PaneRequest::Scroll(ScrollMove::LinesDown(reverse)));

    tester.wait_until("the view is three lines from the top", |tester| {
        tester.snapshot().scroll.lines_below == top - reverse
    });
}

#[test]
fn searching_counts_matches_and_moves_between_them() {
    let tester = pane_with_numbers();
    tester.ask(PaneRequest::Search(SearchRequest::Start("9".into())));
    tester.wait_until("matches are found", |tester| {
        tester.snapshot().search.is_some()
    });
    let results = tester.snapshot().search.clone().unwrap();
    assert_eq!(results.total, 20);
    assert_eq!(results.current_number, 20);

    tester.ask(PaneRequest::Search(SearchRequest::GoToNext));
    tester.wait_until("the first match is shown", |tester| {
        let snapshot = tester.snapshot();
        let search = snapshot.search.as_ref().unwrap();
        search.current_number == 1 && search.current_match.is_some()
    });
    assert!(tester.output().contains("\n9\n"));
    tester.ask(PaneRequest::Search(SearchRequest::GoToPrevious));
    tester.wait_until("the last match is back", |tester| {
        tester.snapshot().search.as_ref().unwrap().current_number == 20
    });
    tester.ask(PaneRequest::Search(SearchRequest::Stop));
    tester.wait_until("the search is over", |tester| {
        tester.snapshot().search.is_none()
    });
}

#[test]
fn a_search_follows_new_output() {
    let tester = waiting_pane();
    tester.run("echo needle");
    tester.ask(PaneRequest::Search(SearchRequest::Start("needle".into())));
    tester.wait_until("two matches are found", |tester| {
        tester
            .snapshot()
            .search
            .as_ref()
            .is_some_and(|search| search.total == 2)
    });
    tester.enter("echo needle");
    tester.wait_until("the new matches are found", |tester| {
        tester
            .snapshot()
            .search
            .as_ref()
            .is_some_and(|search| search.total == 4)
    });
}

#[test]
fn dragging_selects_and_copies_text() {
    let tester = waiting_pane();
    tester.run("echo 'several words here'");
    let row = row_of(&tester, "several words here");
    tester.ask(PaneRequest::Select(SelectionRequest::Start {
        point: output_point(row, 12),
        unit: SelectionUnit::Character,
    }));
    tester.ask(PaneRequest::Select(SelectionRequest::ExtendTo(
        output_point(row, 8),
    )));
    assert_eq!(copied_text(&tester), "words");
    tester.wait_until("the selection is drawn", |tester| {
        tester.snapshot().selection.is_some()
    });
    let selection = tester.snapshot().selection.unwrap();
    assert_eq!(selection.first, output_point(row, 8));
    assert_eq!(selection.last, output_point(row, 12));
}

#[test]
fn words_and_lines_can_be_selected_at_once() {
    let tester = waiting_pane();
    tester.run("echo 'several words here'");
    let row = row_of(&tester, "several words here");
    tester.ask(PaneRequest::Select(SelectionRequest::Start {
        point: output_point(row, 10),
        unit: SelectionUnit::Word,
    }));
    assert_eq!(copied_text(&tester), "words");
    tester.ask(PaneRequest::Select(SelectionRequest::Start {
        point: output_point(row, 10),
        unit: SelectionUnit::Line,
    }));
    assert_eq!(copied_text(&tester), "several words here\n");
    tester.ask(PaneRequest::Select(SelectionRequest::Clear));
    tester.wait_until("nothing is selected", |tester| {
        tester.snapshot().selection.is_none()
    });
}

#[test]
fn text_in_the_command_line_can_be_selected() {
    let tester = waiting_pane();
    tester.ask_text("echo typed words");
    tester.wait_until("the text is typed", |tester| {
        tester.command_line().contains("echo typed words")
    });
    let point = GridPoint {
        area: TextArea::CommandLine,
        visible_row: 1,
        column: 8,
    };
    tester.ask(PaneRequest::Select(SelectionRequest::Start {
        point,
        unit: SelectionUnit::Word,
    }));
    assert_eq!(copied_text(&tester), "typed");
}

#[test]
fn a_selection_stays_in_the_part_where_it_began() {
    let tester = waiting_pane();
    tester.run("echo 'first words'");
    tester.ask_text("typed text");
    tester.wait_until("the text is typed", |tester| {
        tester.command_line().contains("typed text")
    });
    let row = row_of(&tester, "first words");
    let typed_point = GridPoint {
        area: TextArea::CommandLine,
        visible_row: 1,
        column: 6,
    };
    let select = |start, end| {
        let unit = SelectionUnit::Character;
        tester.ask(PaneRequest::Select(SelectionRequest::Start {
            point: start,
            unit,
        }));
        tester.ask(PaneRequest::Select(SelectionRequest::ExtendTo(end)));
    };
    select(output_point(row, 6), typed_point);
    assert_eq!(copied_text(&tester).trim_end(), "words");
    select(typed_point, output_point(row, 0));
    assert!(copied_text(&tester).ends_with("\n❯ typed"));
    tester.wait_until("the selection is drawn", |tester| {
        tester
            .snapshot()
            .selection
            .is_some_and(|cells| cells.first.area == TextArea::CommandLine)
    });
}

#[test]
fn addresses_and_existing_files_are_links() {
    let tester = waiting_pane();
    fs::write(tester.home.join("notes.txt"), "").unwrap();
    tester.run("echo 'see https://example.com/a?b=1, and notes.txt:12:3 or missing.txt'");
    let text = "see https://example.com/a?b=1, and notes.txt:12:3 or missing.txt";
    let row = row_of(&tester, text);
    let link = link_at(&tester, output_point(row, 10)).unwrap();
    assert_eq!(
        link.target,
        LinkTarget::Address("https://example.com/a?b=1".into())
    );
    assert_eq!(link.range.first, output_point(row, 4));
    assert_eq!(link.range.last, output_point(row, 28));

    let link = link_at(&tester, output_point(row, text.find("notes").unwrap())).unwrap();
    assert_eq!(
        link.target,
        LinkTarget::File {
            path: tester.home.join("notes.txt"),
            position: Some(FilePosition {
                line: 12,
                column: Some(3)
            }),
        }
    );
    let missing = text.find("missing").unwrap();
    assert_eq!(link_at(&tester, output_point(row, missing)), None);
}

#[cfg(windows)]
#[test]
fn a_network_path_in_the_output_is_no_link() {
    let network_folder = r"\\localhost\C$\Windows";
    let tester = waiting_pane();
    tester.run(&format!("echo '{network_folder}'"));
    let row = row_of(&tester, network_folder);
    assert_eq!(link_at(&tester, output_point(row, 0)), None);
}

#[test]
fn a_smaller_pane_keeps_its_command_line() {
    let tester = pane_with_numbers();
    tester.ask_text("echo typed");
    let size = PaneSize {
        columns: 40,
        rows: 10,
    };
    tester.ask(PaneRequest::Resize(size));
    tester.wait_until("the pane is smaller", |tester| {
        let snapshot = tester.snapshot();
        snapshot.size == size && tester.command_line().contains("echo typed")
    });
    tester.wait_until_quiet();
    let snapshot = tester.snapshot();
    let command_line = snapshot.command_line.as_ref().unwrap();
    assert_eq!(command_line.rows.len(), 2);
    assert_eq!(snapshot.output_rows.len(), 8);
    assert!(tester.output().ends_with("100\n"));
}
