use std::fs;
use std::path::PathBuf;

use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourChanges, ColourPalette};
use omegaterm_engine::contract::settings::ThemeName;
use omegaterm_engine::settings::colour_sections::ColourSection;
use omegaterm_engine::settings::fish_theme_file::{
    FishThemeProblem, export_fish_theme, import_fish_theme,
};
use omegaterm_engine::settings::fish_theme_reading::read_fish_theme;
use omegaterm_engine::settings::fish_theme_text::fish_theme_text;
use omegaterm_engine::settings::themes::theme_palette;
use tempfile::TempDir;

const BLUE: Colour = Colour::from_hex(0x89b4fa);
const DARK_BLUE: Colour = Colour::from_hex(0x1e66f5);
const GREY: Colour = Colour::from_hex(0x313244);
const THEME_FOR_LIGHT_AND_DARK: &str = "# name: 'Two looks'

[light]
fish_color_command 1e66f5

[dark]
fish_color_command 89b4fa
";

struct ThemeFile {
    path: PathBuf,
    _folder: TempDir,
}

impl ThemeFile {
    fn missing() -> Self {
        let folder = TempDir::new().unwrap();
        Self {
            path: folder.path().join("mine.theme"),
            _folder: folder,
        }
    }

    fn with(contents: &[u8]) -> Self {
        let file = Self::missing();
        fs::write(&file.path, contents).unwrap();
        file
    }

    fn problem(&self) -> FishThemeProblem {
        import_fish_theme(&self.path, &ColourPalette::default()).unwrap_err()
    }
}

fn read(text: &str) -> ColourChanges {
    read_fish_theme(text, &ColourPalette::default())
}

fn command_in(text: &str) -> Option<Colour> {
    read(text).get(&ColourRole::FishColorCommand).copied()
}

fn selection_in(text: &str) -> Option<Colour> {
    read(text).get(&ColourRole::FishColorSelection).copied()
}

#[test]
fn an_exported_theme_brings_back_every_fish_colour() {
    let own_command = ColourChanges::from([(ColourRole::FishColorCommand, BLUE)]);
    let exported = theme_palette(ThemeName::Nord).with_changes(&own_command);
    let file = ThemeFile::missing();

    export_fish_theme(&file.path, &exported).unwrap();
    let imported = import_fish_theme(&file.path, &ColourPalette::default()).unwrap();

    let fish_roles = ColourSection::Fish.all_roles();
    assert_eq!(imported.len(), fish_roles.len());
    for role in fish_roles {
        assert_eq!(imported.get(&role), Some(&exported.colour(role)), "{role}");
    }
}

#[test]
fn an_exported_theme_is_written_the_way_fish_writes_it() {
    let text = fish_theme_text(&ColourPalette::default());

    assert!(text.starts_with("# name: 'omegaTerm'\n# preferred_background: 1a1b26\n\n"));
    assert!(text.contains("\nfish_color_command 7dcfff\n"));
    assert!(text.contains("\nfish_color_selection --background="));
    assert!(!text.contains("bright_black"));
}

#[test]
fn a_theme_with_two_looks_gives_the_one_that_suits_the_background() {
    let on_dark = read_fish_theme(
        THEME_FOR_LIGHT_AND_DARK,
        &theme_palette(ThemeName::TokyoNight),
    );
    let on_light = read_fish_theme(THEME_FOR_LIGHT_AND_DARK, &theme_palette(ThemeName::Paper));

    assert_eq!(on_dark.get(&ColourRole::FishColorCommand), Some(&BLUE));
    assert_eq!(
        on_light.get(&ColourRole::FishColorCommand),
        Some(&DARK_BLUE)
    );
}

#[test]
fn a_theme_with_only_the_other_look_is_used_as_it_is() {
    assert_eq!(
        command_in("[light]\nfish_color_command 1e66f5\n[dark]\n"),
        Some(DARK_BLUE)
    );
}

#[test]
fn every_way_to_write_a_colour_is_read() {
    for text in [
        "fish_color_command 89b4fa",
        "fish_color_command 89B4FA --bold",
        "fish_color_command '--bold' '89b4fa'",
        "  fish_color_command --background=red 89b4fa blue",
        "fish_color_command -b red 89b4fa",
        "set -g fish_color_command 89b4fa",
        "set --global fish_color_command 89b4fa",
        "fish_color_command 89b4fa\r\n",
    ] {
        assert_eq!(command_in(text), Some(BLUE), "{text:?}");
    }
    let short_form = command_in("fish_color_command 0AA");
    assert_eq!(short_form, Some(Colour::from_hex(0x00aaaa)));
}

#[test]
fn colours_behind_text_come_from_the_background_option() {
    for text in [
        "fish_color_selection --background=313244",
        "fish_color_selection white --bold --background=313244",
        "fish_color_selection --background 313244",
        "fish_color_selection white -b 313244",
    ] {
        assert_eq!(selection_in(text), Some(GREY), "{text:?}");
    }
    assert_eq!(selection_in("fish_color_selection white --bold"), None);
}

#[test]
fn colour_names_mean_the_colours_of_the_terminal() {
    let palette = ColourPalette::default();
    for (name, role) in [
        ("black", ColourRole::Black),
        ("red", ColourRole::Red),
        ("green", ColourRole::Green),
        ("yellow", ColourRole::Yellow),
        ("brown", ColourRole::Yellow),
        ("blue", ColourRole::Blue),
        ("magenta", ColourRole::Magenta),
        ("purple", ColourRole::Magenta),
        ("cyan", ColourRole::Cyan),
        ("white", ColourRole::White),
        ("grey", ColourRole::White),
        ("brblack", ColourRole::BrightBlack),
        ("brred", ColourRole::BrightRed),
        ("brgreen", ColourRole::BrightGreen),
        ("bryellow", ColourRole::BrightYellow),
        ("brblue", ColourRole::BrightBlue),
        ("brmagenta", ColourRole::BrightMagenta),
        ("brcyan", ColourRole::BrightCyan),
        ("brwhite", ColourRole::BrightWhite),
        ("normal", ColourRole::Foreground),
        ("--reset", ColourRole::Foreground),
    ] {
        let colour = command_in(&format!("fish_color_command {name}"));
        assert_eq!(colour, Some(palette.colour(role)), "{name}");
    }
    assert_eq!(
        selection_in("fish_color_selection --background=normal"),
        Some(palette.colour(ColourRole::Background))
    );
}

#[test]
fn lines_without_a_fish_colour_are_left_out() {
    let text = "# fish_color_command 89b4fa
fish_color_command
fish_color_valid_path --underline
fish_color_gray 9ca0b0
fish_color_keyword $fish_color_command
background 89b4fa
echo hello
";

    assert_eq!(read(text), ColourChanges::new());
}

#[test]
fn a_file_without_fish_colours_is_refused() {
    let problem = ThemeFile::with(b"[package]\nname = \"omegaterm\"\n").problem();

    assert!(matches!(problem, FishThemeProblem::NoColours));
}

#[test]
fn a_file_that_is_missing_or_not_text_is_refused() {
    for file in [ThemeFile::missing(), ThemeFile::with(&[0xff, 0xfe, 0x00])] {
        let problem = file.problem();
        assert!(matches!(problem, FishThemeProblem::Unreadable(_)));
        assert!(problem.to_string().starts_with("The file can't be read. "));
    }
}
