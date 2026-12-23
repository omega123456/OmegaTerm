use std::fmt::Write as _;
use std::sync::Arc;

use gpui::px;
use image::Rgba;
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::Colour;
use omegaterm_engine::contract::settings::{LookSettings, ThemeName};
use omegaterm_engine::contract::snapshot::{PaneSize, PaneSnapshot};
use omegaterm_engine::settings::themes::theme_palette;
use omegaterm_engine::terminal::emulator::{Emulator, EmulatorSetup};

use super::pane_picture::{MeasuredPicture, PanePicture};
use crate::support::assert_matches_accepted;

const THEME: ThemeName = ThemeName::Graphite;
const COLUMNS: u8 = 32;
const SCREEN: PaneSize = PaneSize {
    columns: 32,
    rows: 10,
};
const EMULATOR_ROWS: std::ops::Range<i32> = 0..10;
const FIRST_ROW_OF_NUMBERS: u8 = 1;
const ROW_OF_EXACT_COLOURS: u8 = 9;
const NAMED_COLOURS: [ColourRole; 16] = [
    ColourRole::Black,
    ColourRole::Red,
    ColourRole::Green,
    ColourRole::Yellow,
    ColourRole::Blue,
    ColourRole::Magenta,
    ColourRole::Cyan,
    ColourRole::White,
    ColourRole::BrightBlack,
    ColourRole::BrightRed,
    ColourRole::BrightGreen,
    ColourRole::BrightYellow,
    ColourRole::BrightBlue,
    ColourRole::BrightMagenta,
    ColourRole::BrightCyan,
    ColourRole::BrightWhite,
];
const NAMED_CODES: [u8; 16] = [
    40, 41, 42, 43, 44, 45, 46, 47, 100, 101, 102, 103, 104, 105, 106, 107,
];
const FIRST_CUBE_NUMBER: u8 = 16;
const FIRST_GREY_NUMBER: u8 = 232;
const CUBE_LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
const CUBE_SIDE: u8 = 6;
const DARKEST_GREY: u8 = 8;
const GREY_STEP: u8 = 10;

struct Place {
    row: u8,
    column: u8,
}

fn named_colour(number: u8) -> Colour {
    theme_palette(THEME).colour(NAMED_COLOURS[usize::from(number)])
}

fn colour_in_the_cube(number: u8) -> Colour {
    let place = number - FIRST_CUBE_NUMBER;
    let level = |step: u8| CUBE_LEVELS[usize::from(step % CUBE_SIDE)];
    Colour {
        red: level(place / (CUBE_SIDE * CUBE_SIDE)),
        green: level(place / CUBE_SIDE),
        blue: level(place),
    }
}

const fn grey(number: u8) -> Colour {
    let level = DARKEST_GREY + GREY_STEP * (number - FIRST_GREY_NUMBER);
    Colour {
        red: level,
        green: level,
        blue: level,
    }
}

fn numbered_colour(number: u8) -> Colour {
    match number {
        ..FIRST_CUBE_NUMBER => named_colour(number),
        FIRST_CUBE_NUMBER..FIRST_GREY_NUMBER => colour_in_the_cube(number),
        FIRST_GREY_NUMBER.. => grey(number),
    }
}

const fn exact_colour(column: u8) -> Colour {
    Colour {
        red: 250 - column * 7,
        green: column * 5,
        blue: 120 + column,
    }
}

fn program_output() -> String {
    let mut output = String::new();
    for code in NAMED_CODES {
        write!(output, "\x1b[{code}m ").unwrap();
    }
    output.push_str("\x1b[0m\r\n");
    for number in 0..=u8::MAX {
        write!(output, "\x1b[48;5;{number}m ").unwrap();
    }
    output.push_str("\x1b[0m\r\n");
    for Colour { red, green, blue } in (0..COLUMNS).map(exact_colour) {
        write!(output, "\x1b[48;2;{red};{green};{blue}m ").unwrap();
    }
    output
}

fn screen_after(output: &str) -> PaneSnapshot {
    let mut emulator = Emulator::new(EmulatorSetup {
        size: SCREEN,
        scrollback_lines: 0,
        palette: Arc::new(theme_palette(THEME)),
    });
    emulator.show(output.as_bytes());
    PaneSnapshot {
        size: SCREEN,
        output_rows: emulator.rows(EMULATOR_ROWS),
        ..PaneSnapshot::default()
    }
}

fn assert_filled(picture: &MeasuredPicture, place: &Place, colour: Colour) {
    let Place { row, column } = *place;
    let expected = Rgba([colour.red, colour.green, colour.blue, u8::MAX]);
    let cell = picture.cell(row.into(), column.into());
    let other = cell.pixels().find(|&&pixel| pixel != expected);
    assert_eq!(other, None, "row {row}, column {column}");
}

#[test]
fn the_colours_of_a_program_reach_the_screen_unchanged() {
    let look = LookSettings {
        theme: THEME,
        ..LookSettings::default()
    };

    let picture = PanePicture::new(px(220.0), screen_after(&program_output()))
        .with_look(look)
        .take_measured();

    for column in 0..FIRST_CUBE_NUMBER {
        assert_filled(&picture, &Place { row: 0, column }, named_colour(column));
    }
    for number in 0..=u8::MAX {
        let place = Place {
            row: FIRST_ROW_OF_NUMBERS + number / COLUMNS,
            column: number % COLUMNS,
        };
        assert_filled(&picture, &place, numbered_colour(number));
    }
    for column in 0..COLUMNS {
        let place = Place {
            row: ROW_OF_EXACT_COLOURS,
            column,
        };
        assert_filled(&picture, &place, exact_colour(column));
    }
    assert_matches_accepted("pane-program-colours", picture.picture());
}
