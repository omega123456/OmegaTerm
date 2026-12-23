use gpui::TestAppContext;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::settings::{MouseSettings, RightClick, SettingChange, Settings};

use super::panel_tester::PanelTester;

#[gpui::test]
fn every_mouse_setting_can_be_changed(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Mouse, cx);

    window.click("copy-on-select");
    window.click("warn-before-pasting");
    window.click("ctrl-c-copies");
    window.click("Right-click in a pane: Opens a menu");

    window.assert_changed(&SettingChange::CopyOnSelect(false));
    window.assert_changed(&SettingChange::WarnBeforePasting(false));
    window.assert_changed(&SettingChange::CtrlCCopies(false));
    window.assert_changed(&SettingChange::RightClick(RightClick::Menu));
}

#[gpui::test]
fn a_change_in_the_file_shows_in_the_open_page(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::Mouse, cx);

    window.use_settings(Settings {
        mouse: MouseSettings {
            copy_on_select: false,
            right_click: RightClick::Menu,
            ..MouseSettings::default()
        },
        ..Settings::default()
    });

    let copies = window
        .accessible("CheckBox", "Copies it straight away")
        .unwrap();
    let opens_menu = window.accessible("RadioButton", "Opens a menu").unwrap();
    assert_eq!(copies.state("toggled"), "False");
    assert_eq!(opens_menu.state("selected"), true);
}
