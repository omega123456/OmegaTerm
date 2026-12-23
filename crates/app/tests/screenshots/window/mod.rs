mod clicking;

use gpui::{point, px};
use omegaterm_app::application::events::{ApplicationEvent, MenuKind, WantedMenu};
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::settings::Settings;

use crate::sample_window::sample_window;
use crate::support::{Screen, assert_matches_accepted};

#[test]
fn the_quit_question_looks_as_accepted() {
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(Settings::default(), cx));

    let screenshot = screen.show_main_window(&application, |cx| {
        application.update(cx, Application::quit_when_agreed);
    });

    assert_matches_accepted("quit_question", &screenshot);
}

#[test]
fn the_new_tab_menu_looks_as_accepted() {
    let settings = Settings::default();
    assert_menu_matches("new_tab_menu", settings, |_| MenuKind::NewTab);
}

#[test]
fn the_tab_menu_looks_as_accepted() {
    let settings = Settings::default();
    assert_menu_matches("tab_menu", settings, |application| {
        MenuKind::Tab(application.workspace().active_tab().unwrap().id)
    });
}

#[test]
fn the_group_menu_looks_as_accepted() {
    let settings = Settings::default();
    assert_menu_matches("group_menu", settings, |application| {
        MenuKind::Group(application.workspace().layout().groups[0].id)
    });
}

#[test]
fn a_menu_with_many_items_stays_inside_the_window_at_200_percent() {
    let mut settings = Settings::default();
    settings.look.app_zoom = 200;
    assert_menu_matches("tab_menu_at_200", settings, |application| {
        MenuKind::Tab(application.workspace().active_tab().unwrap().id)
    });
}

fn assert_menu_matches(
    name: &str,
    settings: Settings,
    kind_of: impl FnOnce(&Application) -> MenuKind,
) {
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(settings, cx));

    let screenshot = screen.show_main_window(&application, |cx| {
        application.update(cx, |application, cx| {
            cx.emit(ApplicationEvent::MenuWanted(WantedMenu {
                kind: kind_of(application),
                position: point(px(160.0), px(80.0)),
            }));
        });
    });

    assert_matches_accepted(name, &screenshot);
}
