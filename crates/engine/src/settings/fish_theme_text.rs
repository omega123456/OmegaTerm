use crate::contract::colour_roles::ColourRole;
use crate::contract::colours::{Colour, ColourPalette};

use super::colour_sections::ColourSection;

pub const BACKGROUND_OPTION: &str = "--background=";

const THEME_NAME: &str = "omegaTerm";

pub fn fish_theme_text(palette: &ColourPalette) -> String {
    let background = six_digits(palette.colour(ColourRole::Background));
    let first_lines = [
        format!("# name: '{THEME_NAME}'"),
        format!("# preferred_background: {background}"),
        String::new(),
    ];
    let colour_lines = ColourSection::Fish
        .all_roles()
        .into_iter()
        .map(|role| format!("{role} {}", fish_colour_text(role, palette.colour(role))));
    first_lines
        .into_iter()
        .chain(colour_lines)
        .map(|line| line + "\n")
        .collect()
}

pub fn fish_colour_text(role: ColourRole, colour: Colour) -> String {
    let digits = six_digits(colour);
    if role.is_background() {
        return format!("{BACKGROUND_OPTION}{digits}");
    }
    digits
}

fn six_digits(colour: Colour) -> String {
    format!("{:06x}", colour.to_hex())
}
