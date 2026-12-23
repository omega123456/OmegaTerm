use std::fs;

use omegaterm_engine::contract::settings::{
    LookSettings, SettingChange, Settings, SettingsRequest,
};

use super::support::{Home, read, read_after};

const CHOICES: &str =
    "50, 60, 70, 75, 80, 85, 90, 95, 100, 105, 110, 115, 120, 125, 130, 140, 150, 175, 200";

fn zoomed(app_zoom: u16) -> Settings {
    Settings::default().with_change(SettingChange::AppZoom(app_zoom))
}

#[test]
fn every_step_is_written_and_read_back_without_a_message() {
    for step in LookSettings::APP_ZOOM_STEPS {
        let change = SettingsRequest::Change(SettingChange::AppZoom(step));
        let home = Home::with_settings("");

        let read_back = read(&home.text_after_request(change));

        assert_eq!(read_back.settings.look.app_zoom, step);
        assert!(read_back.problems.is_empty());
    }
}

#[test]
fn a_value_between_two_steps_goes_to_the_nearest_with_a_message() {
    for (written, used) in [("111", 110), ("113", 115), ("187.6", 200), ("52.5", 50)] {
        let read_back = read(&format!("app_zoom = {written}\n"));

        assert_eq!(read_back.settings.look.app_zoom, used);
        assert_eq!(
            read_back.problems[0].message,
            format!("\"app_zoom\" can be {CHOICES}. The nearest is used: {used}.")
        );
    }
}

#[test]
fn a_value_outside_the_steps_keeps_the_last_one() {
    for written in ["49", "201", "-100", "\"big\""] {
        let read_back = read_after(&format!("app_zoom = {written}\n"), &zoomed(125));

        assert_eq!(read_back.settings.look.app_zoom, 125);
        assert_eq!(
            read_back.problems[0].message,
            format!("\"app_zoom\" can be {CHOICES}. It stays 125.")
        );
    }
}

#[test]
fn a_change_goes_to_the_nearest_step() {
    assert_eq!(zoomed(0).look.app_zoom, 50);
    assert_eq!(zoomed(108).look.app_zoom, 110);
    assert_eq!(zoomed(1000).look.app_zoom, 200);
}

#[test]
fn a_new_zoom_in_the_file_applies_by_itself() {
    let home = Home::with_settings("app_zoom = 100\n");
    let open = home.open_store();

    fs::write(home.settings_file(), "app_zoom = 150\n").unwrap();

    open.wait_for_settings(|settings| settings.look.app_zoom == 150);
}

#[test]
fn undoing_brings_the_last_zoom_back() {
    let open = Home::with_settings("").open_store();
    open.change(SettingChange::AppZoom(150));
    open.change(SettingChange::AppZoom(200));

    open.store.request(SettingsRequest::Undo);

    open.wait_for_settings(|settings| settings.look.app_zoom == 200);
    open.wait_for_settings(|settings| settings.look.app_zoom == 150);
}
