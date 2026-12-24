use std::fs;
use std::path::{Path, PathBuf};

use gpui::{TestAppContext, px, size};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourChanges};
use omegaterm_engine::contract::layout::ColourOwner;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::{
    ColourChange, SettingChange, Settings, SettingsRequest,
};
use tempfile::TempDir;

use super::panel_tester::PanelTester;

const COMMAND: ColourRole = ColourRole::FishColorCommand;
const QUOTE: ColourRole = ColourRole::FishColorQuote;
const BLUE: Colour = Colour::from_hex(0x89b4fa);
const GREEN: Colour = Colour::from_hex(0xa6e3a1);
const TWO_COLOURS: &str = "fish_color_command 89b4fa\nfish_color_quote a6e3a1\n";
const TWO_IMPORTED: &str =
    "Imported 2 colours. 35 have no colour in this file and stay as they are.";
const EXPORTED: &str = "Exported 37 colours to mine.theme.";
const EXPORT_BUTTON: &str = "export-fish-colours";
const IMPORT_BUTTON: &str = "import-fish-colours";
const THIS_TAB: &str = "Where the colour changes: This tab";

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

    fn with(text: &str) -> Self {
        let file = Self::missing();
        fs::write(&file.path, text).unwrap();
        file
    }

    fn text(&self) -> String {
        fs::read_to_string(&self.path).unwrap()
    }
}

fn look_page(cx: &mut TestAppContext) -> PanelTester<'_> {
    let window = PanelTester::open(SettingsPage::Look, cx);
    let has_room_for_the_whole_section = size(px(1200.0), px(2000.0));
    window.cx.simulate_resize(has_room_for_the_whole_section);
    window
}

fn choose_for_export(window: &PanelTester<'_>, file: Option<&Path>) {
    let chosen = file.map(Path::to_path_buf);
    window.cx.simulate_new_path_selection(|_| chosen);
    window.cx.run_until_parked();
}

fn choose_for_import(window: &PanelTester<'_>, file: Option<&Path>) {
    let chosen = file.map(|file| vec![file.to_path_buf()]);
    window.cx.simulate_path_prompt_response(|_| chosen);
    window.cx.run_until_parked();
}

fn says(text: &str, window: &mut PanelTester<'_>) -> bool {
    window.accessible("Status", text).is_some()
}

fn has_outcome(window: &mut PanelTester<'_>) -> bool {
    let elements = window.accessible_elements();
    elements
        .iter()
        .any(|element| element.id().contains("fish-theme-outcome"))
}

fn colour_change(role: ColourRole, colour: Colour) -> SettingChange {
    SettingChange::Colour(ColourChange {
        role,
        colour: Some(colour),
    })
}

fn has_changed_settings(window: &PanelTester<'_>) -> bool {
    window.has_sent(|request| matches!(request, Request::Settings(_)))
}

#[gpui::test]
fn the_colours_in_use_are_exported(cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    window.use_settings(Settings {
        colors: ColourChanges::from([(COMMAND, BLUE)]),
        ..Settings::default()
    });
    let file = ThemeFile::missing();

    window.click(EXPORT_BUTTON);
    choose_for_export(&window, Some(&file.path));

    assert!(file.text().contains("\nfish_color_command 89b4fa\n"));
    assert!(says(EXPORTED, &mut window));
}

#[gpui::test]
fn the_colours_of_the_chosen_scope_are_exported(cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    window.click(THIS_TAB);
    window.go_to_with_tab_key("Command hex value");
    window.type_instead("#89b4fa");
    window.press("enter");
    let of_the_tab = ThemeFile::missing();
    let of_everything = ThemeFile::missing();

    window.click(EXPORT_BUTTON);
    choose_for_export(&window, Some(&of_the_tab.path));
    window.click("Where the colour changes: Everywhere");
    window.click(EXPORT_BUTTON);
    choose_for_export(&window, Some(&of_everything.path));

    assert!(of_the_tab.text().contains("fish_color_command 89b4fa"));
    assert!(of_everything.text().contains("fish_color_command 7dcfff"));
}

#[gpui::test]
fn imported_colours_change_everything_in_one_step(cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    let file = ThemeFile::with(TWO_COLOURS);

    window.click(IMPORT_BUTTON);
    choose_for_import(&window, Some(&file.path));

    window.assert_changed_in_one_step(&[colour_change(COMMAND, BLUE), colour_change(QUOTE, GREEN)]);
    assert!(says(TWO_IMPORTED, &mut window));
}

#[gpui::test]
fn colours_imported_for_one_tab_stay_in_that_tab(cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    let owner = ColourOwner::Tab(window.shown_tab().id);
    let before = window.workspace().own_colours(owner).unwrap();
    let file = ThemeFile::with(TWO_COLOURS);

    window.click(THIS_TAB);
    window.click(IMPORT_BUTTON);
    window.press("cmd-t");
    choose_for_import(&window, Some(&file.path));

    let own = window.workspace().own_colours(owner).unwrap();
    let imported = ColourChanges::from([(COMMAND, BLUE), (QUOTE, GREEN)]);
    assert_eq!(own.colours, imported);
    let new_tab = ColourOwner::Tab(window.shown_tab().id);
    let of_new_tab = window.workspace().own_colours(new_tab).unwrap();
    assert!(of_new_tab.colours.is_empty());
    assert!(window.has_requested(&SettingsRequest::RememberOwnColoursInOneStep(before)));
}

#[gpui::test]
fn colours_for_a_tab_that_was_closed_change_nothing(cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    let file = ThemeFile::with(TWO_COLOURS);
    window.press("cmd-t");
    let tab = window.shown_tab().id;

    window.click(THIS_TAB);
    window.click(IMPORT_BUTTON);
    window.press("cmd-w");
    assert_ne!(window.shown_tab().id, tab);
    choose_for_import(&window, Some(&file.path));

    let refusal = "Nothing was imported, because the tab or group is closed.";
    assert!(says(refusal, &mut window));
    assert!(!has_changed_settings(&window));
}

#[gpui::test]
fn a_file_without_fish_colours_is_refused_in_words(cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    let file = ThemeFile::with("hello\n");

    window.click(IMPORT_BUTTON);
    choose_for_import(&window, Some(&file.path));

    let refusal = "This file has no fish colours. Choose a fish theme file.";
    assert!(says(refusal, &mut window));
    assert!(!has_changed_settings(&window));
}

#[gpui::test]
fn a_file_that_cannot_be_saved_is_explained(cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    let file = ThemeFile::missing();
    let in_missing_folder = file.path.join("mine.theme");

    window.click(EXPORT_BUTTON);
    choose_for_export(&window, Some(&in_missing_folder));

    let statuses = window.accessible_elements();
    assert!(
        statuses
            .iter()
            .any(|status| { status.label().starts_with("The file can't be saved. ") })
    );
}

#[gpui::test]
fn both_buttons_work_with_the_keyboard(cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    let file = ThemeFile::missing();

    window.use_control("Export fish colours", "enter");
    choose_for_export(&window, Some(&file.path));
    window.press("tab");
    assert!(window.has_keyboard_on("Import fish colours"));
    window.press("enter");
    choose_for_import(&window, Some(&file.path));

    assert!(says("Imported 37 colours.", &mut window));
}

#[gpui::test]
fn both_buttons_fit_in_the_panel(cx: &mut TestAppContext) {
    let mut window = look_page(cx);

    let panel = window.place_of("settings-panel");
    let export = window.place_of(EXPORT_BUTTON);
    let import = window.place_of(IMPORT_BUTTON);

    assert!(export.right() < import.left());
    assert!(import.right() < panel.right());
    assert_eq!(export.size, import.size);
}

#[gpui::test]
fn closing_the_file_window_changes_nothing(cx: &mut TestAppContext) {
    let mut window = look_page(cx);

    window.click(EXPORT_BUTTON);
    choose_for_export(&window, None);
    window.click(IMPORT_BUTTON);
    choose_for_import(&window, None);

    assert!(!has_outcome(&mut window));
    assert!(!has_changed_settings(&window));
}

#[gpui::test]
fn the_outcome_goes_away_when_other_colours_are_shown(cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    let file = ThemeFile::missing();
    window.click(EXPORT_BUTTON);
    choose_for_export(&window, Some(&file.path));
    assert!(says(EXPORTED, &mut window));
    assert!(has_outcome(&mut window));

    window.click("Colours of: Terminal");
    assert!(!window.is_on_screen(EXPORT_BUTTON));
    assert!(!window.is_on_screen(IMPORT_BUTTON));

    window.click("Colours of: Fish");
    assert!(window.is_on_screen(EXPORT_BUTTON));
    assert!(!says(EXPORTED, &mut window));
}
