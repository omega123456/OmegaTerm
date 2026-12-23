use gpui::TestAppContext;
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourChanges};
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::{
    ColourChange, LookSettings, MouseSettings, SettingChange, Settings, SettingsRequest,
    ShortcutChange, ShortcutKeys,
};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::settings::shortcuts::with_shortcut;

use super::panel_tester::PanelTester;

const RED: Colour = Colour::from_hex(0xff0000);
const LOOK_QUESTION: &str = "Reset this page? font size to 13, blur to on, 2 colours to the theme's. The colours of groups and tabs stay as they are. Undo brings everything back.";
const QUESTION_FRAME: &str = "page-reset-question";

fn changed_on_two_pages() -> Settings {
    Settings {
        look: LookSettings {
            font_size: 16.0,
            blur: false,
            ..LookSettings::default()
        },
        mouse: MouseSettings {
            copy_on_select: false,
            ..MouseSettings::default()
        },
        colors: ColourChanges::from([(ColourRole::Red, RED), (ColourRole::Accent, RED)]),
        ..Settings::default()
    }
}

fn theme_colour_for(role: ColourRole) -> SettingChange {
    SettingChange::Colour(ColourChange { role, colour: None })
}

fn has_requested_anything(window: &PanelTester<'_>) -> bool {
    window.has_sent(|request| matches!(request, Request::Settings(_)))
}

#[gpui::test]
fn the_question_names_every_change_of_this_page_only(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);
    window.use_settings(changed_on_two_pages());

    window.use_control("Reset this page", "enter");
    assert!(window.accessible("Alert", LOOK_QUESTION).is_some());
    assert!(!has_requested_anything(&window));
    let panel = window.place_of("settings-panel");
    assert!(window.place_of(QUESTION_FRAME).bottom() <= panel.bottom());

    window.press("tab");
    assert!(window.has_keyboard_on("Reset"));
    window.press("enter");
    window.assert_changed_in_one_step(&[
        SettingChange::FontSize(13.0),
        SettingChange::Blur(true),
        theme_colour_for(ColourRole::Red),
        theme_colour_for(ColourRole::Accent),
    ]);
    assert!(!window.is_on_screen(QUESTION_FRAME));
}

#[gpui::test]
fn the_page_stays_as_it_is_without_a_yes(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Mouse, cx);
    window.use_settings(changed_on_two_pages());

    window.use_control("Reset this page", "enter");
    window.press("escape");
    assert!(!window.is_on_screen(QUESTION_FRAME));
    assert!(window.has_keyboard_on("Reset this page"));

    window.press("enter");
    window.click("refuse-page-reset");
    assert!(!window.is_on_screen(QUESTION_FRAME));

    window.click("reset-page");
    window.click("Settings page: Alerts");
    window.click("Settings page: Mouse");
    assert!(!window.is_on_screen(QUESTION_FRAME));
    assert!(!has_requested_anything(&window));
}

#[gpui::test]
fn the_button_is_there_only_while_something_is_changed(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Mouse, cx);
    assert!(!window.is_on_screen("reset-page"));

    window.use_settings(changed_on_two_pages());
    window.click("reset-page");
    assert!(window.is_on_screen(QUESTION_FRAME));

    window.use_settings(Settings::default());
    assert!(!window.is_on_screen("reset-page"));
    window.use_settings(changed_on_two_pages());
    assert!(window.is_on_screen("reset-page"));
    assert!(!window.is_on_screen(QUESTION_FRAME));
}

#[gpui::test]
fn the_keys_page_names_the_shortcuts_of_this_system(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Keys, cx);
    let removed_on = |platform| ShortcutChange {
        platform,
        action: ShortcutAction::Zoom,
        keys: ShortcutKeys::Removed,
    };
    let default = Settings::default();
    let windows_only = with_shortcut(default.shortcuts.clone(), removed_on(Platform::Windows));
    window.use_settings(Settings {
        shortcuts: windows_only.clone(),
        ..Settings::default()
    });
    assert!(!window.is_on_screen("reset-page"));

    window.use_settings(Settings {
        shortcuts: with_shortcut(windows_only, removed_on(Platform::Mac)),
        ..Settings::default()
    });
    window.use_control("Reset this page", "enter");
    let question = "Reset this page? Zoom pane, and back to Cmd+Shift+Enter. The shortcuts for Windows stay as they are. Undo brings everything back.";
    assert!(window.accessible("Alert", question).is_some());
    window.click("accept-page-reset");

    assert!(window.has_requested(&SettingsRequest::RestoreShortcuts(Platform::Mac)));
}
