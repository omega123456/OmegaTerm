use gpui::Keystroke;
use omegaterm_app::application::events::ApplicationEvent;
use omegaterm_app::application::events::RenamedItem;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::problems::SettingsProblem;
use omegaterm_engine::contract::settings::{LookSettings, Settings, TabRows};

use crate::sample_window::sample_window;
use crate::support::{Screen, assert_matches_accepted};

#[test]
fn the_icon_only_tab_bar_looks_as_accepted() {
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(Settings::default(), cx));
    screen.update(|cx| application.update(cx, Application::switch_tab_bar));

    let screenshot = screen.show_main_window(&application, |_| {});

    assert_matches_accepted("tab_bar_icons", &screenshot);
}

#[test]
fn one_line_rows_a_settings_problem_and_renaming_look_as_accepted() {
    let mut screen = Screen::new();
    let settings = Settings {
        look: LookSettings {
            tab_rows: TabRows::OneLine,
            ..LookSettings::default()
        },
        ..Settings::default()
    };
    let application = screen.update(|cx| sample_window(settings, cx));
    let problem = SettingsProblem {
        line: Some(3),
        message: "There is no setting called \"fontsize\". Did you mean \"font_size\"?".into(),
    };

    let screenshot = screen.show_main_window(&application, |cx| {
        application.update(cx, |application, cx| {
            application.receive(Event::SettingsProblemsChanged(vec![problem]), cx);
            let tab = application.workspace().active_tab().unwrap().id;
            cx.emit(ApplicationEvent::RenamingWanted(RenamedItem::Tab(tab)));
        });
    });

    assert_matches_accepted("tab_bar_one_line", &screenshot);
}

#[test]
fn the_row_with_the_keyboard_has_an_outline() {
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(Settings::default(), cx));

    let screenshot = screen.show_main_window(&application, |cx| {
        let window = cx.windows()[0];
        for keys in ["cmd-f6", "up"] {
            let keystroke = Keystroke::parse(keys).unwrap();
            window
                .update(cx, |_, window, cx| window.dispatch_keystroke(keystroke, cx))
                .unwrap();
            window
                .update(cx, |_, window, cx| window.draw(cx).clear(cx))
                .unwrap();
        }
    });

    assert_matches_accepted("tab_bar_keyboard", &screenshot);
}
