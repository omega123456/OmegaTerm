use std::sync::Arc;

use omegaterm_engine::contract::colours::ColourPalette;
use omegaterm_engine::contract::snapshot::{PaneSize, SnapshotRow};
use omegaterm_engine::terminal::emulator::{Emulator, EmulatorSetup};

const COLUMNS: u16 = 20;
const ROWS: u16 = 12;
const CLEAR_SCREEN: &str = "\x1b[H\x1b[2J";

struct Screen {
    emulator: Emulator,
    rows: Vec<Arc<SnapshotRow>>,
}

impl Screen {
    fn showing(lines: &[&str]) -> Self {
        let mut emulator = Emulator::new(EmulatorSetup {
            size: PaneSize {
                columns: COLUMNS,
                rows: ROWS,
            },
            scrollback_lines: 50,
            palette: Arc::new(ColourPalette::default()),
        });
        emulator.show(lines.join("\r\n").as_bytes());
        let rows = emulator.rows(0..ROWS.into());
        Self { emulator, rows }
    }

    fn places_of_rows_after(&mut self, printed: &str) -> Vec<Option<usize>> {
        self.emulator.show(printed.as_bytes());
        self.places_of_rows_from(0)
    }

    fn places_of_rows_from(&mut self, first_line: i32) -> Vec<Option<usize>> {
        let lines = first_line..first_line + i32::from(ROWS);
        let earlier = std::mem::replace(&mut self.rows, self.emulator.rows(lines));
        self.rows
            .iter()
            .map(|row| earlier.iter().position(|last| Arc::ptr_eq(last, row)))
            .collect()
    }
}

const TWELVE_LINES: [&str; 12] = [
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
    "twelve",
];

fn places(places: std::ops::Range<usize>) -> Vec<Option<usize>> {
    places.map(Some).collect()
}

#[test]
fn rows_that_stay_in_place_are_shared_whatever_changes_between_them() {
    let mut screen = Screen::showing(&TWELVE_LINES);
    assert_eq!(screen.places_of_rows_after(""), places(0..12));

    let every_other_row: String = (1..=12)
        .step_by(2)
        .map(|row| format!("\x1b[{row};1Hchanged {row}"))
        .collect();
    let found = screen.places_of_rows_after(&every_other_row);
    for (row, place) in found.into_iter().enumerate() {
        let is_changed = row % 2 == 0;
        assert_eq!(place, (!is_changed).then_some(row));
    }
}

#[test]
fn rows_that_move_up_or_down_are_shared() {
    let mut screen = Screen::showing(&TWELVE_LINES);
    let after_five_new_lines = "\r\na\r\nb\r\nc\r\nd\r\ne";
    let mut expected = places(5..12);
    expected.extend([None; 5]);
    assert_eq!(screen.places_of_rows_after(after_five_new_lines), expected);

    let mut expected = vec![None; 3];
    expected.extend(places(0..9));
    assert_eq!(screen.places_of_rows_from(-3), expected);
}

#[test]
fn rows_of_a_full_screen_program_that_scrolls_back_are_shared() {
    let mut screen = Screen::showing(&["\x1b[?1049h\x1b[H"]);
    screen.places_of_rows_after(&TWELVE_LINES.join("\r\n"));
    let scroll_back = "\x1b[1;11r\x1b[H\x1b[5L1\r\n2\r\n3\r\n4\r\n5\x1b[r";
    let mut expected = vec![None; 5];
    expected.extend(places(0..6));
    expected.push(Some(11));
    assert_eq!(screen.places_of_rows_after(scroll_back), expected);
}

#[test]
fn rows_below_an_inserted_line_are_shared() {
    let mut screen = Screen::showing(&TWELVE_LINES);
    let mut expected = places(0..4);
    expected.push(None);
    expected.extend(places(4..11));
    let insert_line = "\x1b[5;1H\x1b[Linserted";
    assert_eq!(screen.places_of_rows_after(insert_line), expected);
}

#[test]
fn rows_that_become_equal_to_others_do_not_confuse_the_rest() {
    let lines = ["a", "b", "c", "d", "e", "f", "g", "h", "", "i", "", "j"];
    let mut screen = Screen::showing(&lines);
    let clear_some_rows = "\x1b[1;1H\x1b[K\x1b[3;1H\x1b[K\x1b[5;1H\x1b[K\x1b[7;1H\x1b[K";
    let found = screen.places_of_rows_after(clear_some_rows);
    let shown: Vec<_> = screen
        .rows
        .iter()
        .map(|row| row.cells[0].character)
        .collect();
    assert_eq!(
        shown,
        [' ', 'b', ' ', 'd', ' ', 'f', ' ', 'h', ' ', 'i', ' ', 'j']
    );

    for row in [1, 3, 5, 7, 9, 11] {
        assert_eq!(found[row], Some(row));
    }
}

#[test]
fn only_rows_that_look_the_same_are_shared() {
    let mut screen = Screen::showing(&TWELVE_LINES);
    let same_text_in_red = "\x1b[1;1H\x1b[31mone\x1b[0m";
    let same_text_with_a_mark = "\x1b[2;4H\u{301}";
    let mut expected = places(0..12);
    expected[0] = None;
    expected[1] = None;
    let printed = format!("{same_text_in_red}\x1b[2;1Htwo{same_text_with_a_mark}");
    assert_eq!(screen.places_of_rows_after(&printed), expected);

    let full_row = "x".repeat(COLUMNS.into());
    let mut screen = Screen::showing(&[&full_row]);
    assert!(!screen.rows[0].continues_on_next_row);
    let found = screen.places_of_rows_after("y");
    assert!(screen.rows[0].continues_on_next_row);
    assert_eq!(found[0], None);
}

#[test]
fn a_screen_with_only_new_rows_shows_all_of_them() {
    let mut screen = Screen::showing(&TWELVE_LINES);
    let new_lines: Vec<_> = (0..12).map(|number| format!("new {number}")).collect();
    let printed = CLEAR_SCREEN.to_owned() + &new_lines.join("\r\n");
    assert_eq!(screen.places_of_rows_after(&printed), [None; 12]);
    let fresh = Screen::showing(&new_lines.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(screen.rows, fresh.rows);
}
