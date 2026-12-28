use std::sync::Arc;

use alacritty_terminal::index::Line;
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourPalette};
use omegaterm_engine::contract::settings::CursorShape;
use omegaterm_engine::contract::snapshot::{
    Cell, CellColour, CellWidth, MouseReporting, PaneSize, UnderlineShape,
};
use omegaterm_engine::terminal::colour_marks::{
    ROLE_OF_PROMPT_SYMBOL, ROLE_OF_PROMPT_SYMBOL_AFTER_FAILURE,
};
use omegaterm_engine::terminal::emulator::{Emulator, EmulatorSetup};
use omegaterm_engine::terminal::styled_text::StyledText;

const SIZE: PaneSize = PaneSize {
    columns: 20,
    rows: 5,
};

fn emulator() -> Emulator {
    Emulator::new(EmulatorSetup {
        size: SIZE,
        scrollback_lines: 50,
        palette: Arc::new(ColourPalette::default()),
    })
}

fn cells_after(text: &str) -> Vec<Cell> {
    let mut emulator = emulator();
    emulator.show(text.as_bytes());
    emulator.rows(0..1).remove(0).cells.clone()
}

const fn role(role: ColourRole) -> CellColour {
    CellColour::Role(role)
}

#[test]
fn painted_text_shows_the_same_styles_again() {
    let text = "\x1b[1;31;44ma\x1b[0;2;3;9;4:3;58;5;2mb\x1b[0;38;5;110;48;2;1;2;3mc\x1b[0;4:2md\x1b[0;4:4me\x1b[0;4:5mf\x1b[0;4mg";
    let cells = cells_after(text);
    let mut painted = StyledText::default();
    for cell in &cells {
        painted.add(&cell.character.to_string(), cell.style);
    }
    assert_eq!(cells_after(&painted.finish()), cells);
}

#[test]
fn colours_become_roles_numbers_or_exact_values() {
    let cells = cells_after("\x1b[31ma\x1b[38;5;9mb\x1b[38;5;110mc\x1b[38;2;1;2;3md\x1b[0;42me");
    assert_eq!(cells[0].style.foreground, role(ColourRole::Red));
    assert_eq!(cells[1].style.foreground, role(ColourRole::BrightRed));
    assert_eq!(cells[2].style.foreground, CellColour::Indexed(110));
    let exact = CellColour::Exact(Colour::from_hex(0x0001_0203));
    assert_eq!(cells[3].style.foreground, exact);
    assert_eq!(cells[4].style.background, role(ColourRole::Green));
    assert_eq!(cells[5], Cell::default());
}

#[test]
fn all_sixteen_usual_colours_have_their_role() {
    let names = [
        "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
    ];
    for (number, name) in names.into_iter().enumerate() {
        let cells = cells_after(&format!("\x1b[3{number}ma\x1b[9{number}mb"));
        let normal = ColourRole::from_name(name).unwrap();
        let bright = ColourRole::from_name(&format!("bright_{name}")).unwrap();
        assert_eq!(cells[0].style.foreground, role(normal));
        assert_eq!(cells[1].style.foreground, role(bright));
    }
}

#[test]
fn a_shorter_scrollback_forgets_old_lines() {
    let mut emulator = emulator();
    emulator.show("line\r\n".repeat(40).as_bytes());
    emulator.keep_scrollback_lines(10);
    assert_eq!(emulator.history_lines(), 10);
}

#[test]
fn inverse_and_hidden_text_are_resolved() {
    let cells = cells_after("\x1b[7ma\x1b[0;8mb");
    assert_eq!(cells[0].style.foreground, role(ColourRole::Background));
    assert_eq!(cells[0].style.background, role(ColourRole::Foreground));
    assert_eq!(cells[1].style.foreground, cells[1].style.background);
}

#[test]
fn every_text_style_is_kept() {
    let cells = cells_after("\x1b[1ma\x1b[0;2mb\x1b[0;3mc\x1b[0;9md");
    assert!(cells[0].style.is_bold);
    assert!(cells[1].style.is_faint);
    assert!(cells[2].style.is_italic);
    assert!(cells[3].style.is_struck_through);

    let shapes = [
        ("4", UnderlineShape::Single),
        ("4:2", UnderlineShape::Double),
        ("4:3", UnderlineShape::Curly),
        ("4:4", UnderlineShape::Dotted),
        ("4:5", UnderlineShape::Dashed),
    ];
    for (code, shape) in shapes {
        let cells = cells_after(&format!("\x1b[{code};58;5;1ma"));
        let underline = cells[0].style.underline.unwrap();
        assert_eq!(underline.shape, shape);
        assert_eq!(underline.colour, Some(role(ColourRole::Red)));
    }
}

#[test]
fn wide_and_combining_characters_keep_their_cells() {
    let cells = cells_after("日e\u{301}");
    assert_eq!(cells[0].character, '日');
    assert_eq!(cells[0].width, CellWidth::Double);
    assert_eq!(cells[1].width, CellWidth::CoveredByPrevious);
    assert_eq!(cells[2].combining_characters.as_deref(), Some("\u{301}"));
}

fn combining_characters_after(text: &str, column: usize) -> usize {
    let mut emulator = emulator();
    emulator.show(text.as_bytes());
    emulator.finish_update();
    let row = emulator.rows(0..1).remove(0);
    let characters = row.cells[column].combining_characters.as_deref();
    characters.unwrap_or_default().chars().count()
}

#[test]
fn a_cell_holds_a_limited_number_of_combining_characters() {
    const MANY: usize = 100_000;
    let marks = "\u{301}".repeat(MANY);
    let marks_after_moving_back = "\x1b[1;2H\u{301}".repeat(MANY);
    let last_column = usize::from(SIZE.columns) - 1;
    let last_letter = "x".repeat(SIZE.columns.into());
    let cases = [
        ("a letter", format!("a{marks}"), 0),
        ("a wide character", format!("日{marks}"), 0),
        (
            "the last column",
            format!("{last_letter}{marks}"),
            last_column,
        ),
        ("an empty line", marks.clone(), 0),
        ("moving back", format!("a{marks_after_moving_back}"), 0),
        ("a repetition", format!("a\u{301}\x1b[{}b", u16::MAX), 0),
        ("an update", format!("\x1b[?2026ha{marks}\x1b[?2026l"), 0),
        ("a late update", format!("\x1b[?2026ha{marks}"), 0),
    ];
    let counts =
        cases.map(|(place, text, column)| (place, combining_characters_after(&text, column)));
    assert!(counts.iter().all(|(_, count)| *count == 32), "{counts:?}");
}

#[test]
fn text_after_a_full_cell_is_shown_as_usual() {
    let marks = "\u{301}".repeat(40);
    let cells = cells_after(&format!("a{marks}b\u{302}"));
    assert_eq!(cells[1].character, 'b');
    assert_eq!(cells[1].combining_characters.as_deref(), Some("\u{302}"));
}

#[test]
fn text_of_every_script_stays_whole() {
    let texts = [
        "हिन्दी क्षत्रिय",
        "ที่นี่ น้ำ",
        "བསྒྲུབས་",
        "مُحَمَّدٌ",
        "בְּרֵאשִׁית",
        "👨\u{200d}👩\u{200d}👧\u{200d}👦",
        "🇭🇺🇯🇵",
        "🏴\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f}",
    ];
    for text in texts {
        let mut emulator = emulator();
        emulator.show(text.as_bytes());
        assert_eq!(emulator.row_text(Line(0)), text);
    }
}

#[test]
fn unchanged_rows_are_shared_even_after_scrolling() {
    let mut emulator = emulator();
    emulator.show(b"one\r\ntwo\r\nthree\r\nfour\r\nfive");
    let before = emulator.rows(0..5);
    emulator.show(b"\r\nsix");
    let after = emulator.rows(0..5);
    for row in 0..4 {
        assert!(Arc::ptr_eq(&before[row + 1], &after[row]));
    }
}

#[test]
fn scrolled_lines_are_counted_even_with_a_full_scrollback() {
    let mut emulator = emulator();
    let first = emulator.show("line\r\n".repeat(100).as_bytes());
    assert!(first.scrolled_lines >= 50);
    let second = emulator.show(b"line\r\nline\r\n");
    assert_eq!(second.scrolled_lines, 2);
    assert_eq!(emulator.history_lines(), 50);
}

#[test]
fn questions_are_answered_from_the_palette() {
    let mut emulator = emulator();
    let answer = emulator.show(b"\x1b]11;?\x07\x1b]4;1;?\x07\x1b]12;?\x07\x1b[6n\x1b[18t");
    assert!(answer.replies.contains("]11;rgb:1a1a/1b1b/2626"));
    assert!(answer.replies.contains("]4;1;rgb:f7f7/7676/8e8e"));
    assert!(answer.replies.contains("]12;rgb:7a7a/a2a2/f7f7"));
    assert!(answer.replies.contains("\x1b[1;1R"));
    assert!(answer.replies.contains("\x1b[8;5;20t"));

    let changed = emulator.show(b"\x1b]11;#ffffff\x07\x1b]11;?\x07");
    assert!(changed.replies.contains("rgb:ffff/ffff/ffff"));
}

#[test]
fn titles_and_bells_are_reported() {
    let mut emulator = emulator();
    let reaction = emulator.show(b"\x1b]2;building\x07\x07");
    assert_eq!(reaction.title.as_deref(), Some("building"));
    assert!(reaction.has_rung);
    assert_eq!(emulator.show(b"text").title, None);
}

#[test]
fn a_program_never_reads_or_writes_the_clipboard() {
    let mut emulator = emulator();
    let reaction = emulator.show(b"\x1b]52;c;aGk=\x07\x1b]52;c;?\x07");
    assert_eq!(reaction.replies, "");
}

#[test]
fn modes_and_cursor_shapes_are_known() {
    let mut emulator = emulator();
    assert_eq!(emulator.shown_cursor().unwrap().requested_shape, None);
    let shapes = [
        (2, CursorShape::Block),
        (4, CursorShape::Underline),
        (6, CursorShape::Bar),
    ];
    for (code, shape) in shapes {
        emulator.show(format!("\x1b[{code} q").as_bytes());
        let cursor = emulator.shown_cursor().unwrap();
        assert_eq!(cursor.requested_shape, Some(shape));
    }
    emulator.show(b"\x1b[?25l\x1b[?2004h\x1b[?1049h\x1b[?1002h");
    assert_eq!(emulator.shown_cursor(), None);
    let modes = emulator.program_modes();
    assert!(modes.has_bracketed_paste && modes.has_alternate_screen);
    assert_eq!(modes.mouse, MouseReporting::ClicksAndDrags);
    emulator.show(b"\x1b[?1003h");
    assert_eq!(emulator.program_modes().mouse, MouseReporting::Everything);
}

#[test]
fn an_unfinished_update_can_be_finished_late() {
    let mut emulator = emulator();
    emulator.show(b"\x1b[?2026hhalf");
    assert!(emulator.unfinished_update_ends().is_some());
    assert_eq!(emulator.rows_with_content(), 0);
    emulator.finish_update();
    assert_eq!(emulator.live_text()[0], "half");
    assert!(emulator.unfinished_update_ends().is_none());
}

#[test]
fn the_text_for_agent_rules_leaves_the_prompt_symbol_out() {
    let mut emulator = emulator();
    let painted_symbol = |role: ColourRole| {
        let mut symbol = StyledText::default();
        symbol.add_coloured("❯", role);
        symbol.finish()
    };
    let usual = painted_symbol(ROLE_OF_PROMPT_SYMBOL);
    let failed = painted_symbol(ROLE_OF_PROMPT_SYMBOL_AFTER_FAILURE);
    emulator.show(format!("{usual} agent --yes\r\n").as_bytes());
    emulator.show(format!("~/shop {failed} agent\r\n").as_bytes());
    emulator.show("❯ of an agent\r\n\x1b[31m❯\x1b[0m in red".as_bytes());

    assert_eq!(
        emulator.live_text()[..4],
        ["agent --yes", "~/shop agent", "❯ of an agent", "❯ in red"]
    );
    assert_eq!(emulator.row_text(Line(0)), "❯ agent --yes");
}

#[test]
fn a_wrapped_line_is_found_from_its_start() {
    let mut emulator = emulator();
    emulator.show(b"first\r\n");
    emulator.show("x".repeat(45).as_bytes());
    assert_eq!(emulator.cursor_row(), 3);
    assert_eq!(emulator.first_row_of_cursor_line(), 1);
    assert!(emulator.rows(1..2)[0].continues_on_next_row);
}
