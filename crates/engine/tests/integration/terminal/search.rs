use std::sync::Arc;
use std::time::Duration;

use alacritty_terminal::index::{Column, Line, Point};
use alacritty_terminal::term::search::Match;
use omegaterm_engine::contract::colours::ColourPalette;
use omegaterm_engine::contract::snapshot::{PaneSize, TextArea};
use omegaterm_engine::terminal::emulator::{Emulator, EmulatorSetup, Reaction};
use omegaterm_engine::terminal::search::{Search, pause_after_search};
use omegaterm_engine::terminal::view::VisibleLines;

const SIZE: PaneSize = PaneSize {
    columns: 20,
    rows: 5,
};
const SCROLLBACK_LINES: usize = 10;
const EVERY_LINE: std::ops::Range<i32> = -100..100;

struct SearchedOutput {
    emulator: Emulator,
    search: Search,
}

impl SearchedOutput {
    fn start(printed: &str, searched: &str) -> Self {
        let mut emulator = Emulator::new(EmulatorSetup {
            size: SIZE,
            scrollback_lines: SCROLLBACK_LINES,
            palette: Arc::new(ColourPalette::default()),
        });
        emulator.show(printed.as_bytes());
        let search = Search::start(searched, &emulator).unwrap();
        Self { emulator, search }
    }

    fn print(&mut self, text: &str) {
        let reaction = self.emulator.show(text.as_bytes());
        self.search
            .note_output(&reaction, self.emulator.history_lines());
    }

    fn search_again(&mut self) {
        self.search.search_again(&self.emulator);
    }

    fn matches(&self) -> Vec<Match> {
        self.search.matches_on(EVERY_LINE).collect()
    }

    fn matched_lines(&self) -> Vec<String> {
        self.matches()
            .iter()
            .map(|found| self.emulator.row_text(found.start().line))
            .collect()
    }

    fn current_line(&self) -> Option<String> {
        let current = self.search.current_match()?;
        Some(self.emulator.row_text(current.start().line))
    }
}

fn needles(numbers: std::ops::Range<usize>) -> String {
    numbers
        .map(|number| format!("needle {number}\r\n"))
        .collect()
}

#[test]
fn matches_stay_on_their_lines_while_other_lines_are_printed() {
    let mut output = SearchedOutput::start(&needles(0..3), "needle");
    for number in 0..6 {
        output.print(&format!("other {number}\r\n"));
        assert_eq!(output.matched_lines(), ["needle 0", "needle 1", "needle 2"]);
        assert_eq!(output.current_line().unwrap(), "needle 2");
    }
    let before = output.matches();
    output.search_again();
    assert_eq!(output.matches(), before);
}

#[test]
fn matches_on_lines_that_leave_a_full_history_are_forgotten() {
    let mut output = SearchedOutput::start(&needles(0..14), "needle");
    assert_eq!(output.search.total(), 14);
    output.print("other\r\nother\r\nother\r\n");

    assert_eq!(output.search.total(), 11);
    assert_eq!(output.matched_lines()[0], "needle 3");
    assert_eq!(output.search.current_number(), 11);
    assert_eq!(output.current_line().unwrap(), "needle 13");

    let before = output.matches();
    output.search_again();
    assert_eq!(output.matches(), before);
    assert_eq!(output.search.current_number(), 11);
}

#[test]
fn a_forgotten_current_match_gives_way_to_the_first_that_is_left() {
    let mut output = SearchedOutput::start(&needles(0..14), "needle");
    output.search.go_to_next();
    assert_eq!(output.current_line().unwrap(), "needle 0");
    output.print("other\r\nother\r\n");
    assert_eq!(output.search.current_number(), 1);
    assert_eq!(output.current_line().unwrap(), "needle 2");

    output.print(&"other\r\n".repeat(20));
    assert_eq!(output.search.total(), 0);
    assert_eq!(output.search.current_number(), 0);
    assert_eq!(output.search.current_match(), None);
    output.search.go_to_next();
    assert_eq!(output.search.current_match(), None);
}

#[test]
fn a_match_over_two_lines_is_forgotten_with_its_first_line() {
    let wrapped = "x".repeat(17) + "needle\r\n";
    let mut output = SearchedOutput::start(&wrapped, "needle");
    output.print(&"\r\n".repeat(11));
    output.print("\r\n");
    let found = output.search.current_match().unwrap();
    assert_eq!(*found.start(), Point::new(Line(-10), Column(17)));
    assert_eq!(*found.end(), Point::new(Line(-9), Column(2)));

    output.print("\r\n");
    assert_eq!(output.search.total(), 0);
    output.search_again();
    assert_eq!(output.search.total(), 0);
}

#[test]
fn a_shorter_history_forgets_its_matches() {
    let mut output = SearchedOutput::start(&needles(0..14), "needle");
    output.emulator.keep_scrollback_lines(2);
    output
        .search
        .note_output(&Reaction::default(), output.emulator.history_lines());
    assert_eq!(output.search.total(), 6);
    assert_eq!(output.matched_lines()[0], "needle 8");
}

#[test]
fn clearing_everything_leaves_no_match_behind() {
    for clear in ["\x1b[H\x1b[2J\x1b[3J", "\x1b[3J\x1b[H\x1b[2J", "\x1bc"] {
        let mut output = SearchedOutput::start(&needles(0..14), "needle");
        output.print(clear);
        assert_eq!(output.matches(), [], "{clear:?}");
        assert_eq!(output.search.current_number(), 0);

        output.print("needle again");
        assert!(output.search.next_search().is_some());
        output.search_again();
        assert_eq!(output.matched_lines().last().unwrap(), "needle again");
        assert_eq!(output.current_line().unwrap(), "needle again");
    }
}

#[test]
fn a_cleared_screen_moves_its_matches_into_the_history() {
    let mut output = SearchedOutput::start(&needles(0..6), "needle");
    output.print("\x1b[H\x1b[2J");
    assert_eq!(output.matched_lines().len(), 6);
    assert_eq!(output.matched_lines()[5], "needle 5");
    assert_eq!(output.search.current_match().unwrap().start().line, -1);
}

#[test]
fn matches_never_cross_between_the_usual_and_the_alternate_screen() {
    for printed_lines in [2, 14] {
        let mut output = SearchedOutput::start(&needles(0..printed_lines), "needle");
        output.print("\x1b[?1049h\x1b[Hfull screen needle");
        assert_eq!(output.matches(), []);
        output.search_again();
        assert_eq!(output.matched_lines(), ["full screen needle"]);

        output.print("\x1b[?1049l");
        assert_eq!(output.matches(), []);
        output.search_again();
        assert_eq!(output.search.total(), printed_lines);
        assert_eq!(
            output.current_line().unwrap(),
            format!("needle {}", printed_lines - 1)
        );
    }
}

#[test]
fn a_new_size_forgets_the_matches_until_the_next_search() {
    let mut output = SearchedOutput::start("0123456789 needle\r\n", "needle");
    output.emulator.resize(PaneSize { columns: 8, ..SIZE });
    output.search.note_new_layout();
    assert_eq!(output.matches(), []);
    assert_eq!(output.search.current_match(), None);
    output.search_again();
    let found = output.search.current_match().unwrap();
    assert_eq!(output.current_line().unwrap(), "89 needl");
    assert_eq!(found.end().line, found.start().line + 1);
}

#[test]
fn only_matches_on_the_visible_lines_are_shown() {
    let wrapped = "x".repeat(17) + "needle\r\n";
    let printed = needles(0..4) + &wrapped + &needles(4..8);
    let mut output = SearchedOutput::start(&printed, "needle");
    output.print("other\r\n");
    let all = output.matches();
    let first_line_of_all = -i32::try_from(output.emulator.history_lines()).unwrap();
    for first_line in first_line_of_all..=0 {
        let lines = VisibleLines {
            area: TextArea::Output,
            first_line,
            rows: 3,
            columns: SIZE.columns.into(),
        };
        let expected: Vec<_> = all.iter().filter_map(|found| lines.cells(found)).collect();
        let results = lines.search_results(&output.search);
        assert_eq!(results.visible_matches, expected);
        assert_eq!(results.total, 9);
    }
}

#[test]
fn a_search_follows_only_after_new_output() {
    let mut output = SearchedOutput::start("needle", "needle");
    assert_eq!(output.search.next_search(), None);
    output.print(" and needle");
    assert!(output.search.next_search().is_some());
    output.search_again();
    assert_eq!(output.search.total(), 2);
    assert_eq!(output.search.next_search(), None);
}

#[test]
fn a_slow_search_is_followed_by_a_longer_pause() {
    let usual = pause_after_search(Duration::from_millis(1));
    assert_eq!(pause_after_search(Duration::ZERO), usual);
    let after_slow_search = pause_after_search(Duration::from_millis(80));
    assert_eq!(after_slow_search, Duration::from_millis(800));
    assert!(usual < after_slow_search);
}
