use std::cell::OnceCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use omegaterm_app::settings_panel::fonts::{has_letters_and_digits, monospace_fonts};
use omegaterm_app::window::update_stage::UpdateStage;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::problems::SettingsProblem;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::settings::{LookSettings, Settings, ThemeName};

use crate::sample_window::sample_window;
use crate::support::{Screen, assert_matches_accepted};

const FONTS_OF_PICTURES: [&str; 4] = ["Wingdings", "Wingdings 2", "Wingdings 3", "Webdings"];
const PART_OF_THE_ARRIVAL: Duration = Duration::from_millis(25);

fn assert_page_matches(name: &str, page: SettingsPage, settings: Settings) {
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(settings, cx));

    let screenshot = screen.show_main_window(&application, |cx| {
        application.update(cx, |application, cx| application.open_settings(page, cx));
    });

    assert_matches_accepted(name, &screenshot);
}

#[test]
fn the_general_page_looks_as_accepted() {
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(Settings::default(), cx));

    let screenshot = screen.show_main_window(&application, |cx| {
        application.update(cx, |application, cx| {
            application.open_settings(SettingsPage::General, cx);
            application.show_update(UpdateStage::UpToDate, cx);
            application.receive(
                Event::SettingsProblemsChanged(vec![SettingsProblem {
                    line: Some(3),
                    message: "There is no setting called \"fontsize\". Did you mean \"font_size\"?"
                        .into(),
                }]),
                cx,
            );
        });
    });

    assert_matches_accepted("settings_general", &screenshot);
}

#[test]
fn the_look_page_looks_as_accepted() {
    assert_page_matches("settings_look", SettingsPage::Look, Settings::default());
}

#[test]
fn the_panes_show_right_up_to_the_arriving_panel_of_a_see_through_window() {
    let look = LookSettings {
        opacity: 80,
        ..LookSettings::default()
    };
    let settings = Settings {
        look,
        ..Settings::default()
    };
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(settings, cx));
    screen.update(|cx| cx.set_reduce_motion(false));
    screen.wait_before_picture(PART_OF_THE_ARRIVAL);

    let screenshot = screen.show_main_window(&application, |cx| {
        application.update(cx, |application, cx| {
            application.open_settings(SettingsPage::Look, cx);
        });
    });

    assert_matches_accepted("settings_arriving", &screenshot);
}

#[test]
fn the_look_page_in_a_light_theme_looks_as_accepted() {
    let look = LookSettings {
        theme: ThemeName::Paper,
        opacity: 80,
        ..LookSettings::default()
    };
    let settings = Settings {
        look,
        ..Settings::default()
    };
    assert_page_matches("settings_look_light", SettingsPage::Look, settings);
}

#[test]
fn the_keys_page_looks_as_accepted() {
    assert_page_matches("settings_keys", SettingsPage::Keys, Settings::default());
}

#[test]
fn the_mouse_page_looks_as_accepted() {
    assert_page_matches("settings_mouse", SettingsPage::Mouse, Settings::default());
}

#[test]
fn the_alerts_page_looks_as_accepted() {
    assert_page_matches("settings_alerts", SettingsPage::Alerts, Settings::default());
}

#[test]
fn only_monospace_fonts_can_be_chosen() {
    let mut screen = Screen::new();
    let found: Rc<OnceCell<Arc<[String]>>> = Rc::default();
    let keep_found = Rc::clone(&found);
    screen.update(|cx| {
        let search = monospace_fonts(cx);
        cx.spawn(async move |_| keep_found.set(search.await).unwrap())
            .detach();
    });
    screen.finish_waiting_work();

    let fonts = found.get().unwrap();
    assert!(fonts.contains(&"JetBrains Mono".into()));
    assert!(fonts.contains(&"Menlo".into()));
    assert!(!fonts.contains(&"Helvetica".into()));
    assert!(!fonts.contains(&"Wingdings 2".into()));
}

#[test]
fn a_font_of_pictures_has_no_letters_and_digits() {
    let screen = Screen::new();
    let text_system = screen.text_system();

    for name in FONTS_OF_PICTURES {
        assert!(!has_letters_and_digits(name, text_system), "{name}");
    }
    for name in ["Menlo", "Monaco", "Courier New", "Helvetica"] {
        assert!(has_letters_and_digits(name, text_system), "{name}");
    }
}
