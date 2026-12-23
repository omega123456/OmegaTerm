use gpui::TestAppContext;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::settings::{
    CursorShape, LookSettings, SettingChange, Settings, SettingsRequest, TabRows, ThemeName,
};

use super::panel_tester::PanelTester;

fn with_look(look: LookSettings) -> Settings {
    Settings {
        look,
        ..Settings::default()
    }
}

#[gpui::test]
fn every_choice_on_the_page_can_be_changed(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);

    window.click("theme-Nord");
    window.click("follow-system");
    window.use_control("Join symbols such as => and != (ligatures)", "space");
    window.use_control("Underline", "enter");
    window.use_control("One line", "enter");

    assert!(window.has_requested(&SettingsRequest::ChooseTheme(ThemeName::Nord)));
    window.assert_changed(&SettingChange::FollowSystem(true));
    window.assert_changed(&SettingChange::Ligatures(false));
    window.assert_changed(&SettingChange::Cursor(CursorShape::Underline));
    window.assert_changed(&SettingChange::TabRows(TabRows::OneLine));
}

#[gpui::test]
fn every_slider_moves_by_its_own_step(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);

    window.use_control("Font size", "right");
    window.use_control("Line height", "right");
    window.use_control("Space around text", "left");
    window.use_control("Background opacity", "left");

    window.assert_changed(&SettingChange::FontSize(13.5));
    window.assert_changed(&SettingChange::LineHeight(1.55));
    window.assert_changed(&SettingChange::PanePadding(11));
    window.assert_changed(&SettingChange::Opacity(99));
}

#[gpui::test]
fn the_blur_can_be_chosen_only_behind_a_see_through_window(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);
    let blur = "Blur what's behind the window";
    assert!(!window.accessible("CheckBox", blur).unwrap().can_be_used());

    window.use_settings(with_look(LookSettings {
        opacity: 80,
        ..LookSettings::default()
    }));
    window.use_control(blur, "space");

    window.assert_changed(&SettingChange::Blur(false));
}

#[gpui::test]
fn a_change_in_the_file_shows_in_the_open_page(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);

    window.use_settings(with_look(LookSettings {
        theme: ThemeName::Paper,
        font_family: "Menlo".into(),
        font_size: 17.0,
        cursor: CursorShape::Hollow,
        ..LookSettings::default()
    }));

    let theme = window.accessible("RadioButton", "Paper theme").unwrap();
    let font = window.accessible("ComboBox", "Font").unwrap();
    let size = window.accessible("Slider", "Font size").unwrap();
    let cursor = window.accessible("RadioButton", "Hollow").unwrap();
    assert_eq!(theme.state("selected"), true);
    assert_eq!(font.state("value"), "Menlo");
    assert_eq!(size.state("numeric_value"), 17.0);
    assert_eq!(cursor.state("selected"), true);
}

#[gpui::test]
fn another_font_can_be_chosen(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Look, cx);

    window.use_control("Font", "enter down enter");

    let has_chosen_font = window.has_sent(|request| {
        matches!(
            request,
            omegaterm_engine::contract::requests::Request::Settings(SettingsRequest::Change(
                SettingChange::FontFamily(_)
            ))
        )
    });
    assert!(has_chosen_font);
}
