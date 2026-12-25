use alacritty_terminal::vte::ansi::Rgb;

use crate::contract::colour_roles::ColourRole;
use crate::contract::colours::{Colour, ColourPalette};

const MARK_RED: u8 = 0x39;
const MARK_GREEN: u8 = 0xc7;
const FIRST_MARK_BLUE: usize = 0x55;

pub const ROLE_OF_PROMPT_SYMBOL: ColourRole = ColourRole::FishColorNormal;
pub const ROLE_OF_PROMPT_SYMBOL_AFTER_FAILURE: ColourRole = ColourRole::Red;

const ANSI_ROLES: [ColourRole; 16] = [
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
const CUBE_START: u8 = 16;
const CUBE_LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
const CUBE_SIDE: usize = CUBE_LEVELS.len();
const GREY_START: u8 = 232;
const DARKEST_GREY: u8 = 8;
const GREY_STEP: u8 = 10;

pub fn mark_of(role: ColourRole) -> Colour {
    let position = ColourRole::ALL
        .iter()
        .position(|candidate| *candidate == role)
        .unwrap_or_default();
    Colour {
        red: MARK_RED,
        green: MARK_GREEN,
        blue: u8::try_from(FIRST_MARK_BLUE + position).unwrap_or(u8::MAX),
    }
}

pub fn role_marked_by(colour: Rgb) -> Option<ColourRole> {
    let is_mark = colour.r == MARK_RED && colour.g == MARK_GREEN;
    if !is_mark {
        return None;
    }
    let position = usize::from(colour.b).checked_sub(FIRST_MARK_BLUE)?;
    ColourRole::ALL.get(position).copied()
}

pub fn marks_prompt_symbol(colour: Rgb) -> bool {
    let role = role_marked_by(colour);
    [ROLE_OF_PROMPT_SYMBOL, ROLE_OF_PROMPT_SYMBOL_AFTER_FAILURE]
        .iter()
        .any(|symbol_role| role == Some(*symbol_role))
}

pub fn ansi_role(number: u8) -> Option<ColourRole> {
    ANSI_ROLES.get(usize::from(number)).copied()
}

pub fn numbered_colour(number: u8, palette: &ColourPalette) -> Colour {
    if let Some(role) = ansi_role(number) {
        return palette.colour(role);
    }
    if number >= GREY_START {
        let level = DARKEST_GREY + GREY_STEP * (number - GREY_START);
        return Colour {
            red: level,
            green: level,
            blue: level,
        };
    }
    let position = usize::from(number - CUBE_START);
    Colour {
        red: CUBE_LEVELS[position / (CUBE_SIDE * CUBE_SIDE)],
        green: CUBE_LEVELS[position / CUBE_SIDE % CUBE_SIDE],
        blue: CUBE_LEVELS[position % CUBE_SIDE],
    }
}
