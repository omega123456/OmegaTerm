use gpui::{ClipboardItem, TestAppContext, px, size};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourChanges};
use omegaterm_engine::contract::layout::ColourOwner;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::{
    ColourChange, LookSettings, SettingChange, Settings, SettingsRequest,
};

use super::panel_tester::PanelTester;

const COMMAND: ColourRole = ColourRole::FishColorCommand;
const FIELD: &str = "Command hex value";
const HEIGHT: f32 = 700.0;
const BUTTON: &str = "choose-fish_color_command";
const THEME_COLOUR: &str = "#7dcfff";
const SOFT_BLUE: Colour = Colour::from_hex(0xc0caf5);
const RED_SWATCH: &str = "swatch-#f87171";
const RED: Colour = Colour::from_hex(0xf87171);
const REFUSAL: &str =
    "Not a colour. Type six digits like #c0caf5, or three like #abc. The colour is still #7dcfff.";

fn command_to(colour: Option<Colour>) -> SettingChange {
    SettingChange::Colour(ColourChange {
        role: COMMAND,
        colour,
    })
}

fn settings_with(colour: Colour) -> Settings {
    Settings {
        colors: ColourChanges::from([(COMMAND, colour)]),
        ..Settings::default()
    }
}

fn clipboard(window: &PanelTester<'_>) -> Option<String> {
    window.cx.read_from_clipboard().and_then(|item| item.text())
}

fn look_page(cx: &mut TestAppContext) -> PanelTester<'_> {
    PanelTester::open(SettingsPage::Look, cx)
}

#[gpui::test]
fn every_row_shows_the_hex_value_in_use(cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    assert_eq!(window.text_in_field(FIELD), THEME_COLOUR);

    window.use_settings(settings_with(SOFT_BLUE));

    assert_eq!(window.text_in_field(FIELD), "#c0caf5");
}

#[gpui::test]
fn the_hex_value_of_a_row_can_be_copied_and_pasted(cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    window.go_to_with_tab_key(FIELD);

    window.press_editing_shortcut('a');
    window.press_editing_shortcut('c');
    assert_eq!(clipboard(&window), Some(THEME_COLOUR.into()));

    let copied_without_hash = ClipboardItem::new_string("c0caf5".into());
    window.cx.write_to_clipboard(copied_without_hash);
    window.press_editing_shortcut('a');
    window.press_editing_shortcut('v');
    window.press("enter");
    window.assert_changed(&command_to(Some(SOFT_BLUE)));
    assert_eq!(window.text_in_field(FIELD), "#c0caf5");
}

#[gpui::test]
fn all_three_ways_to_write_a_colour_are_used(cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    window.go_to_with_tab_key(FIELD);

    for (typed, colour) in [
        ("#c0caf5", SOFT_BLUE),
        ("22d3ee", Colour::from_hex(0x22d3ee)),
        ("#abc", Colour::from_hex(0xaabbcc)),
    ] {
        window.type_instead(typed);
        assert!(!window.has_changed_setting(&command_to(Some(colour))));
        window.press("tab shift-tab");
        window.assert_changed(&command_to(Some(colour)));
    }
}

#[gpui::test]
fn anything_else_is_refused_in_words_and_changes_nothing(cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    window.go_to_with_tab_key(FIELD);

    for typed in ["", "blue", "#12345", "#c0caf5ff"] {
        window.type_instead(typed);
        assert!(window.accessible("Status", REFUSAL).is_none(), "{typed:?}");
        window.press("enter");
        assert!(window.accessible("Status", REFUSAL).is_some(), "{typed:?}");
        assert_eq!(window.text_in_field(FIELD), typed);

        window.press("escape");
        assert!(window.accessible("Status", REFUSAL).is_none(), "{typed:?}");
        assert_eq!(window.text_in_field(FIELD), THEME_COLOUR);
        assert!(window.has_keyboard_on(FIELD));
    }

    let has_changed = window.has_sent(|request| matches!(request, Request::Settings(_)));
    assert!(!has_changed);
}

#[gpui::test]
fn the_open_picker_holds_the_colour_in_use_ready_to_copy(cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    window.click(BUTTON);
    assert!(window.is_on_screen("colour-picker"));

    let swatch = window.place_of(RED_SWATCH).center();
    window.move_pointer_to(swatch);
    window.press_editing_shortcut('a');
    window.press_editing_shortcut('c');

    assert_eq!(clipboard(&window), Some(THEME_COLOUR.into()));
}

#[gpui::test]
fn a_value_typed_in_the_picker_is_used_and_shown(cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    window.use_control("Command colour", "enter");

    window.type_instead("#abc");
    window.press("enter");

    window.assert_changed(&command_to(Some(Colour::from_hex(0xaabbcc))));
    assert!(window.is_on_screen("colour-picker"));
}

#[gpui::test]
fn the_colour_from_before_can_be_brought_back(cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    window.click(BUTTON);
    assert!(!window.is_on_screen("back-to-colour-before"));

    window.click(RED_SWATCH);
    window.assert_changed(&command_to(Some(RED)));
    window.use_settings(settings_with(RED));
    assert_eq!(window.text_in_field(FIELD), "#f87171");
    window.click("back-to-colour-before");

    window.assert_changed_in_one_step(&[command_to(None)]);
    assert!(window.is_on_screen("colour-picker"));
}

#[gpui::test]
fn an_own_colour_from_before_comes_back_too(cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    window.use_settings(settings_with(SOFT_BLUE));

    window.use_control("Command colour", "enter");
    window.press("tab tab tab right enter shift-tab shift-tab shift-tab");
    assert!(window.has_keyboard_on("Go back to #c0caf5"));
    window.press("enter");

    window.assert_changed_in_one_step(&[command_to(Some(SOFT_BLUE))]);
}

#[gpui::test]
fn the_palette_is_one_stop_of_the_tab_key_with_arrows_inside(cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    window.use_settings(settings_with(RED));
    window.use_control("Command colour", "enter");

    window.press("tab tab tab");
    assert!(window.has_keyboard_on("#f87171"));
    window.press("right");
    assert!(window.has_keyboard_on("#fca5a5"));
    window.press("left up");
    assert!(window.has_keyboard_on("#9ca3af"));
    window.press("up");
    assert!(window.has_keyboard_on("#9ca3af"));
    window.press("down down space");

    window.assert_changed(&command_to(Some(Colour::from_hex(0xfb923c))));
}

#[gpui::test]
fn a_colour_of_a_tab_goes_back_in_a_step_of_its_own(cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    let owner = ColourOwner::Tab(window.shown_tab().id);
    window.click("Where the colour changes: This tab");

    window.click(BUTTON);
    window.click(RED_SWATCH);
    let with_red = window.workspace().own_colours(owner).unwrap();
    window.click("back-to-colour-before");

    let own = window.workspace().own_colours(owner).unwrap();
    assert!(own.colours.is_empty());
    assert!(window.has_requested(&SettingsRequest::RememberOwnColoursInOneStep(with_red)));
}

#[gpui::test]
fn the_sliders_change_the_colour(cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    window.click(BUTTON);
    window.click("Choose with: Sliders");

    window.go_to_with_tab_key("Lightness");
    window.press("left");

    let is_darker = window.has_sent(|request| {
        let Request::Settings(SettingsRequest::Change(SettingChange::Colour(change))) = request
        else {
            return false;
        };
        change.colour.is_some_and(|colour| colour.green < 0xcf)
    });
    assert!(is_darker);
}

#[gpui::test]
fn escape_closes_the_picker_and_then_leaves_the_panel(cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    window.use_control("Command colour", "enter");

    window.type_instead("blu");
    window.press("escape");
    assert!(window.is_on_screen("colour-picker"));
    window.press("escape");
    assert!(!window.is_on_screen("colour-picker"));
    assert!(window.has_keyboard_on("Command colour"));
    window.press("escape");

    assert!(window.has_keyboard_on("Terminal"));
}

#[gpui::test]
fn a_click_beside_the_picker_or_on_its_button_closes_it(cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    let has_room_below_the_button = size(px(1400.0), px(1400.0));
    window.cx.simulate_resize(has_room_below_the_button);

    window.click(BUTTON);
    window.click("Settings page: Look");
    assert!(!window.is_on_screen("colour-picker"));

    window.click(BUTTON);
    window.click(BUTTON);
    assert!(!window.is_on_screen("colour-picker"));
}

#[gpui::test]
fn the_picker_closes_when_another_tab_is_shown(cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    window.click(BUTTON);

    window.press("cmd-t");

    assert!(!window.is_on_screen("colour-picker"));
}

#[gpui::test]
fn the_rows_show_the_colours_of_the_chosen_scope(cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    window.click("Where the colour changes: This tab");
    window.go_to_with_tab_key(FIELD);
    window.type_instead("#c0caf5");
    window.press("enter");
    assert_eq!(window.text_in_field(FIELD), "#c0caf5");

    window.click("Where the colour changes: Everywhere");

    assert_eq!(window.text_in_field(FIELD), THEME_COLOUR);
}

fn assert_picker_fits_at_every_zoom(width: f32, cx: &mut TestAppContext) {
    let mut window = look_page(cx);
    window.cx.simulate_resize(size(px(width), px(HEIGHT)));
    window.use_control("Command colour", "enter");

    for app_zoom in LookSettings::APP_ZOOM_STEPS {
        let look = LookSettings {
            app_zoom,
            ..LookSettings::default()
        };
        window.use_settings(Settings {
            look,
            ..Settings::default()
        });

        let row = window.place_of("colour-fish_color_command");
        let field = window.place_of("hex-fish_color_command");
        let picker = window.place_of("colour-picker");
        assert!(field.right() < row.right(), "{app_zoom}");
        assert!(picker.left() >= px(0.0), "{app_zoom}");
        assert!(picker.right() <= px(width), "{app_zoom}");
        assert!(picker.top() >= px(0.0), "{app_zoom}");
        assert!(picker.bottom() <= px(HEIGHT), "{app_zoom}");
    }
}

#[gpui::test]
fn the_row_and_the_picker_fit_at_every_zoom(cx: &mut TestAppContext) {
    assert_picker_fits_at_every_zoom(1400.0, cx);
}

#[gpui::test]
fn the_row_and_the_picker_fit_in_a_narrow_window_at_every_zoom(cx: &mut TestAppContext) {
    assert_picker_fits_at_every_zoom(560.0, cx);
}
