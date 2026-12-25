use gpui::{Pixels, Point, TestAppContext, point, px, size};
use omegaterm_engine::contract::prompt::{
    FolderStyle, PromptColour, PromptLines, PromptOrder, PromptPart, PromptPartColour,
    PromptPartShown, PromptSettings, PromptSymbol,
};
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::{
    GeneralSettings, LookSettings, SettingChange, Settings,
};
use serde_json::Value;

use crate::support::window_tester::{AccessibleElement, WindowTester};

use super::panel_tester::PanelTester;

const PAGES: [&str; 6] = ["General", "Look", "Prompt", "Keys", "Mouse", "Alerts"];
const DOUBLE_ZOOM: u16 = 200;
const HAIR: Pixels = px(1.0);

fn with_prompt(prompt: PromptSettings) -> Settings {
    Settings {
        prompt,
        ..Settings::default()
    }
}

fn with_shells_own_prompt(prompt: PromptSettings) -> Settings {
    Settings {
        general: GeneralSettings {
            shell_prompt: true,
            ..GeneralSettings::default()
        },
        prompt,
        ..Settings::default()
    }
}

fn symbol(text: &str) -> PromptSymbol {
    PromptSymbol::try_from(text.to_owned()).unwrap()
}

fn shown(part: PromptPart, is_shown: bool) -> SettingChange {
    SettingChange::PromptPartShown(PromptPartShown { part, is_shown })
}

fn coloured(part: PromptPart, colour: Option<PromptColour>) -> SettingChange {
    SettingChange::PromptPartColour(PromptPartColour { part, colour })
}

fn moved(part: PromptPart, place: usize) -> SettingChange {
    SettingChange::PromptParts(PromptOrder::default().with_part_at(part, place))
}

fn place_of_row(window: &mut WindowTester<'_>, part: PromptPart) -> Point<Pixels> {
    window.place_of(&format!("part-{part}")).center()
}

fn heights_of_rows(window: &mut WindowTester<'_>) -> Vec<Pixels> {
    let parts = PromptPart::ALL.iter();
    parts.map(|part| place_of_row(window, *part).y).collect()
}

fn spoken_preview(window: &mut WindowTester<'_>) -> String {
    let elements = window.accessible_elements();
    let mut labels = elements.iter().map(AccessibleElement::label);
    let preview = labels.find(|label| label.starts_with("Preview: "));
    preview.unwrap().to_owned()
}

fn has_requested_anything(window: &PanelTester<'_>) -> bool {
    window.has_sent(|request| matches!(request, Request::Settings(_)))
}

#[gpui::test]
fn every_prompt_setting_can_be_changed(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Prompt, cx);

    window.click("shell-prompt");
    window.use_control("Username", "space");
    window.use_control("Git changes", "space");
    window.use_control("Clock", "space");
    window.use_control("One line", "enter");
    window.use_control("Empty line between commands", "space");
    window.use_control("Folder", "enter down enter");

    window.assert_changed(&SettingChange::ShellPrompt(true));
    window.assert_changed(&shown(PromptPart::Username, false));
    window.assert_changed(&shown(PromptPart::Changes, false));
    window.assert_changed(&shown(PromptPart::Clock, true));
    window.assert_changed(&SettingChange::PromptLines(PromptLines::One));
    window.assert_changed(&SettingChange::PromptEmptyLine(true));
    window.assert_changed(&SettingChange::PromptFolder(FolderStyle::Always));
}

#[gpui::test]
fn the_symbol_and_the_seconds_are_typed(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Prompt, cx);

    window.go_to_with_tab_key("Symbol where you type");
    window.type_instead("$");
    window.press("enter");
    window.assert_changed(&SettingChange::PromptSymbol(symbol("$")));

    window.go_to_with_tab_key("Times from, in seconds");
    window.type_instead("0");
    window.press("enter");
    window.assert_changed(&SettingChange::PromptTimeFrom(0));
}

#[gpui::test]
fn a_refused_symbol_and_number_are_explained(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Prompt, cx);

    window.go_to_with_tab_key("Symbol where you type");
    window.type_instead("long");
    window.press("enter");
    let refusal = "Not saved. Type up to 3 characters. The symbol is still ❯.";
    assert!(window.accessible("Status", refusal).is_some());

    window.go_to_with_tab_key("Times from, in seconds");
    window.type_instead("3601");
    window.press("enter");
    let refusal = "Not saved. Type a whole number from 0 to 3600. The number is still 3.";
    assert!(window.accessible("Status", refusal).is_some());
    assert!(!has_requested_anything(&window));
}

#[gpui::test]
fn ticking_keeps_every_row_in_its_place(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Prompt, cx);
    let before = heights_of_rows(&mut window);

    window.use_settings(with_prompt(PromptSettings {
        hidden: PromptPart::ALL.iter().copied().collect(),
        ..PromptSettings::default()
    }));

    assert_eq!(heights_of_rows(&mut window), before);
    window.click("move-username");
    window.press("down");
    window.assert_changed(&moved(PromptPart::Username, 1));
}

#[gpui::test]
fn a_part_is_dragged_down_and_up(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Prompt, cx);

    let target = place_of_row(&mut window, PromptPart::Exit);
    window.drag("move-username", target);
    window.assert_changed(&moved(PromptPart::Username, 4));

    let target = place_of_row(&mut window, PromptPart::Username);
    window.drag("move-clock", target);
    window.assert_changed(&moved(PromptPart::Clock, 0));
}

#[gpui::test]
fn the_arrow_keys_move_a_part_and_keep_the_keyboard_on_it(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Prompt, cx);

    window.use_control("Move Branch", "up");
    window.assert_changed(&moved(PromptPart::Branch, 1));
    let parts = PromptOrder::default().with_part_at(PromptPart::Branch, 1);
    window.use_settings(with_prompt(PromptSettings {
        parts,
        ..PromptSettings::default()
    }));
    assert!(window.has_keyboard_on("Move Branch"));

    window.press("up");
    window.assert_changed(&moved(PromptPart::Branch, 0));
}

#[gpui::test]
fn a_part_at_an_end_stays_there(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Prompt, cx);

    window.use_control("Move Username", "up");
    window.use_control("Move Clock", "down");

    assert!(!has_requested_anything(&window));
}

#[gpui::test]
fn a_part_gets_one_of_eight_colours(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Prompt, cx);

    window.use_control("Colour of Folder", "enter");
    assert!(
        window
            .accessible("RadioGroup", "Colour of Folder")
            .is_some()
    );
    for name in [
        "text colour",
        "quiet text",
        "red",
        "yellow",
        "green",
        "cyan",
        "blue",
        "magenta",
    ] {
        assert!(window.accessible("RadioButton", name).is_some(), "{name}");
    }

    window.use_control("magenta", "enter");
    let magenta = PromptColour::Magenta;
    window.assert_changed(&coloured(PromptPart::Folder, Some(magenta)));
    window.use_settings(with_prompt(PromptSettings {
        colors: [(PromptPart::Folder, magenta)].into(),
        ..PromptSettings::default()
    }));
    let chosen = window.accessible("RadioButton", "magenta").unwrap();
    assert_eq!(*chosen.state("selected"), Value::Bool(true));

    window.press("escape");
    assert!(!window.is_on_screen("prompt-colours"));
    assert!(window.has_keyboard_on("Colour of Folder"));
}

#[gpui::test]
fn the_reset_of_a_part_brings_back_its_tick_and_its_colour(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Prompt, cx);
    window.use_settings(with_prompt(PromptSettings {
        hidden: [].into(),
        colors: [(PromptPart::Clock, PromptColour::Green)].into(),
        ..PromptSettings::default()
    }));

    window.use_control("Reset Clock to off and its own colour", "enter");

    window.assert_changed_in_one_step(&[
        shown(PromptPart::Clock, false),
        coloured(PromptPart::Clock, None),
    ]);
}

#[gpui::test]
fn the_preview_follows_the_settings_in_a_place_of_fixed_height(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Prompt, cx);
    let before = window.place_of("prompt-preview");
    let usual = "Preview: robin ~/Projects/omegaTerm main* ↑2 exit 127 took 42s ❯";
    assert!(spoken_preview(&mut window).starts_with(usual));

    window.use_settings(with_prompt(PromptSettings {
        hidden: PromptPart::ALL.iter().copied().collect(),
        symbol: symbol("$"),
        ..PromptSettings::default()
    }));

    assert_eq!(spoken_preview(&mut window), "Preview: $");
    assert_eq!(window.place_of("prompt-preview"), before);
}

#[gpui::test]
fn the_page_cannot_be_used_while_the_shell_shows_its_own_prompt(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Prompt, cx);
    window.use_settings(with_shells_own_prompt(PromptSettings {
        empty_line: true,
        lines: PromptLines::One,
        ..PromptSettings::default()
    }));

    for selector in ["show-username", "prompt-empty-line", "move-folder"] {
        if window.is_on_screen(selector) {
            window.click(selector);
        }
    }
    assert!(!has_requested_anything(&window));
    for label in [
        "Move Folder",
        "Colour of Folder",
        "Reset the layout to Two lines",
    ] {
        assert!(window.accessible("Button", label).is_none(), "{label}");
    }
    let elements = window.accessible_elements();
    let username = elements
        .iter()
        .find(|element| element.label() == "Username");
    assert!(username.is_none_or(|username| !username.can_be_clicked()));

    window.use_control("Show my shell's own prompt", "space");
    window.assert_changed(&SettingChange::ShellPrompt(false));
    window.press("tab");
    let own_prompt = window.place_of("own-prompt");
    let labels_inside = ["Username", "Two lines", "Folder", "Symbol where you type"];
    assert!(own_prompt.size.height > px(0.0));
    for label in labels_inside {
        assert!(!window.has_keyboard_on(label), "{label}");
    }
}

#[gpui::test]
fn the_names_of_all_pages_fit_beside_each_other(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Prompt, cx);
    window.cx.simulate_resize(size(px(1600.0), px(900.0)));
    expect_page_names_in_the_panel(&mut window);

    window.use_settings(Settings {
        look: LookSettings {
            app_zoom: DOUBLE_ZOOM,
            ..LookSettings::default()
        },
        ..Settings::default()
    });
    expect_page_names_in_the_panel(&mut window);
}

fn expect_page_names_in_the_panel(window: &mut PanelTester<'_>) {
    let panel = window.place_of("settings-panel");
    let mut end_of_last = point(panel.left(), panel.top());
    for page in PAGES {
        let place = window.place_of(&format!("Settings page: {page}"));
        assert!(place.left() + HAIR >= end_of_last.x, "{page}");
        assert!(place.right() <= panel.right() + HAIR, "{page}");
        end_of_last = place.top_right();
    }
}
