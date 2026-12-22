use gpui::{Hsla, rgb};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourPalette};
use omegaterm_engine::contract::snapshot::CellColour;

const FIRST_CUBE_NUMBER: u8 = 16;
const FIRST_GREY_NUMBER: u8 = 232;
const CUBE_LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
const CUBE_SIDE: u8 = 6;
const DARKEST_GREY: u8 = 8;
const GREY_STEP: u8 = 10;

pub fn drawing_colour(colour: Colour) -> Hsla {
    rgb(colour.to_hex()).into()
}

pub fn role_colour(palette: &ColourPalette, role: ColourRole) -> Hsla {
    drawing_colour(palette.colour(role))
}

pub fn cell_colour(palette: &ColourPalette, colour: CellColour) -> Hsla {
    match colour {
        CellColour::Role(role) => role_colour(palette, role),
        CellColour::Indexed(number) => drawing_colour(numbered_colour(number)),
        CellColour::Exact(colour) => drawing_colour(colour),
    }
}

pub const fn role_of(colour: CellColour) -> Option<ColourRole> {
    match colour {
        CellColour::Role(role) => Some(role),
        CellColour::Indexed(_) | CellColour::Exact(_) => None,
    }
}

fn numbered_colour(number: u8) -> Colour {
    if number >= FIRST_GREY_NUMBER {
        return grey(number - FIRST_GREY_NUMBER);
    }
    cube_colour(number.saturating_sub(FIRST_CUBE_NUMBER))
}

const fn grey(step: u8) -> Colour {
    let level = DARKEST_GREY + step * GREY_STEP;
    Colour {
        red: level,
        green: level,
        blue: level,
    }
}

fn cube_colour(place: u8) -> Colour {
    let level = |side: u8| CUBE_LEVELS[usize::from(side % CUBE_SIDE)];
    Colour {
        red: level(place / CUBE_SIDE / CUBE_SIDE),
        green: level(place / CUBE_SIDE),
        blue: level(place),
    }
}
