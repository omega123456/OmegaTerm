use gpui::{Keystroke, MouseMoveEvent, Pixels, PlatformInput, Point, point, px};
use omegaterm_app::application::events::ApplicationEvent;
use omegaterm_app::application::events::RenamedItem;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::problems::SettingsProblem;
use omegaterm_engine::contract::settings::{LookSettings, Settings, TabRows};

use crate::sample_window::sample_window;
use crate::support::{Screen, assert_matches_accepted};

const ON_THE_TAB_WITH_THREE_PANES: Point<Pixels> = point(px(100.0), px(172.0));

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

#[test]
fn the_three_dots_show_beside_the_number_of_panes_of_the_row_pointed_at() {
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(Settings::default(), cx));

    let screenshot = screen.show_main_window(&application, |cx| {
        let pointer = PlatformInput::MouseMove(MouseMoveEvent {
            position: ON_THE_TAB_WITH_THREE_PANES,
            ..MouseMoveEvent::default()
        });
        cx.windows()[0]
            .update(cx, |_, window, cx| {
                window.draw(cx).clear(cx);
                window.dispatch_event(pointer, cx);
                window.draw(cx).clear(cx);
            })
            .unwrap();
    });

    assert_matches_accepted("tab_bar_pointed_at", &screenshot);
}
