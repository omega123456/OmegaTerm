use crate::contract::colour_roles::ColourRole;
use crate::contract::colours::{Colour, ColourChanges, ColourPalette};

use super::colour_sections::ColourSection;
use super::contrast::is_dark;
use super::fish_theme_text::BACKGROUND_OPTION;

const COMMENT_START: char = '#';
const SECTION_START: char = '[';
const SECTION_END: char = ']';
const LIGHT_SECTION: &str = "light";
const DARK_SECTION: &str = "dark";
const QUOTES: [char; 2] = ['\'', '"'];
const SET_COMMAND: &str = "set";
const OPTION_START: char = '-';
const BACKGROUND_OPTIONS_WITH_A_SPACE: [&str; 2] = ["--background ", "-b "];
const WORDS_FOR_THE_DEFAULT_COLOUR: [&str; 2] = ["normal", "--reset"];

#[derive(Default)]
struct ThemeSection {
    name: String,
    colours: ColourChanges,
}

impl ThemeSection {
    fn called(name: &str) -> Self {
        Self {
            name: name.into(),
            colours: ColourChanges::new(),
        }
    }
}

pub fn read_fish_theme(text: &str, palette: &ColourPalette) -> ColourChanges {
    let mut sections = sections_of(text, palette);
    sections.retain(|section| !section.colours.is_empty());
    let wanted_name = section_name_for(palette);
    let wanted = sections
        .iter()
        .position(|section| section.name == wanted_name)
        .unwrap_or_default();
    sections
        .into_iter()
        .nth(wanted)
        .map(|section| section.colours)
        .unwrap_or_default()
}

fn section_name_for(palette: &ColourPalette) -> &'static str {
    match is_dark(palette.colour(ColourRole::Background)) {
        true => DARK_SECTION,
        false => LIGHT_SECTION,
    }
}

fn sections_of(text: &str, palette: &ColourPalette) -> Vec<ThemeSection> {
    let mut finished = Vec::new();
    let mut current = ThemeSection::default();
    for line in text.lines().map(str::trim) {
        if let Some(name) = section_name_in(line) {
            finished.push(current);
            current = ThemeSection::called(name);
        }
        current.colours.extend(colour_in(line, palette));
    }
    finished.push(current);
    finished
}

fn section_name_in(line: &str) -> Option<&str> {
    line.strip_prefix(SECTION_START)?.strip_suffix(SECTION_END)
}

fn colour_in(line: &str, palette: &ColourPalette) -> Option<(ColourRole, Colour)> {
    if line.starts_with(COMMENT_START) {
        return None;
    }
    let line = with_joined_background_option(line);
    let mut words = line
        .split_whitespace()
        .map(|word| word.trim_matches(QUOTES))
        .skip_while(|word| is_before_the_name(word));
    let role = ColourRole::from_name(words.next()?)?;
    if role.section() != ColourSection::Fish {
        return None;
    }
    let colour = words
        .filter_map(|word| colour_word(word, role))
        .find_map(|word| colour_called(word, role, palette))?;
    Some((role, colour))
}

fn with_joined_background_option(line: &str) -> String {
    BACKGROUND_OPTIONS_WITH_A_SPACE
        .iter()
        .fold(line.into(), |joined: String, option| {
            joined.replace(option, BACKGROUND_OPTION)
        })
}

fn is_before_the_name(word: &str) -> bool {
    word == SET_COMMAND || word.starts_with(OPTION_START)
}

fn colour_word(word: &str, role: ColourRole) -> Option<&str> {
    if role.is_background() {
        return word.strip_prefix(BACKGROUND_OPTION);
    }
    Some(word)
}

fn colour_called(word: &str, role: ColourRole, palette: &ColourPalette) -> Option<Colour> {
    if WORDS_FOR_THE_DEFAULT_COLOUR.contains(&word) {
        return Some(palette.colour(default_role_behind(role)));
    }
    if let Some(terminal_role) = terminal_role_called(word) {
        return Some(palette.colour(terminal_role));
    }
    Colour::from_typed_text(word)
}

const fn default_role_behind(role: ColourRole) -> ColourRole {
    match role.is_background() {
        true => ColourRole::Background,
        false => ColourRole::Foreground,
    }
}

fn terminal_role_called(fish_name: &str) -> Option<ColourRole> {
    match fish_name {
        "black" => Some(ColourRole::Black),
        "red" => Some(ColourRole::Red),
        "green" => Some(ColourRole::Green),
        "yellow" | "brown" => Some(ColourRole::Yellow),
        "blue" => Some(ColourRole::Blue),
        "magenta" | "purple" => Some(ColourRole::Magenta),
        "cyan" => Some(ColourRole::Cyan),
        "white" | "grey" => Some(ColourRole::White),
        "brblack" | "brgrey" => Some(ColourRole::BrightBlack),
        "brred" => Some(ColourRole::BrightRed),
        "brgreen" => Some(ColourRole::BrightGreen),
        "bryellow" | "brbrown" => Some(ColourRole::BrightYellow),
        "brblue" => Some(ColourRole::BrightBlue),
        "brmagenta" | "brpurple" => Some(ColourRole::BrightMagenta),
        "brcyan" => Some(ColourRole::BrightCyan),
        "brwhite" => Some(ColourRole::BrightWhite),
        _ => None,
    }
}
