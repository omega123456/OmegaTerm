use gpui::{App, Entity, Pixels, Point, point, px};
use omegaterm_app::application::events::{ApplicationEvent, MenuKind, WantedMenu};
use omegaterm_app::application::questions::ClosingTarget;
use omegaterm_app::application::state::Application;
use omegaterm_app::window::update_stage::UpdateStage;
use omegaterm_engine::contract::settings::{LookSettings, Settings, ThemeName};

use crate::alerts::receive_notices;
use crate::sample_window::sample_window;
use crate::support::{Screen, assert_matches_accepted, point_at, press_in_window, press_mouse_at};

const REOPEN: Point<Pixels> = point(px(612.0), px(626.0));
const DOWNLOAD: Point<Pixels> = point(px(86.0), px(634.0));
const QUIT_AND_STOP: Point<Pixels> = point(px(683.0), px(503.0));
const DONT_ASK_AGAIN: Point<Pixels> = point(px(420.0), px(352.0));
const POPUP: Point<Pixels> = point(px(940.0), px(615.0));
const RENAME: Point<Pixels> = point(px(260.0), px(100.0));

fn assert_looks_match(name: &str, prepare: impl Fn(&Entity<Application>, &mut App)) {
    let themes = [("dark", ThemeName::default()), ("light", ThemeName::Paper)];
    for (kind, theme) in themes {
        let settings = Settings {
            look: LookSettings {
                theme,
                ..LookSettings::default()
            },
            ..Settings::default()
        };
        let mut screen = Screen::new();
        let application = screen.update(|cx| sample_window(settings, cx));

        let screenshot = screen.show_main_window(&application, |cx| prepare(&application, cx));

        assert_matches_accepted(&format!("{name}_{kind}"), &screenshot);
    }
}

fn close_a_tab(application: &Entity<Application>, cx: &mut App) {
    application.update(cx, Application::open_default_tab);
    press_in_window("cmd-w", cx);
}

#[test]
fn the_offer_to_reopen_looks_as_accepted() {
    assert_looks_match("reopen", close_a_tab);
}

#[test]
fn the_offer_to_reopen_looks_as_accepted_when_it_is_pointed_at() {
    assert_looks_match("reopen_pointed_at", |application, cx| {
        close_a_tab(application, cx);
        point_at(REOPEN, cx);
    });
}

#[test]
fn the_offer_to_reopen_looks_as_accepted_when_it_is_pressed() {
    assert_looks_match("reopen_pressed", |application, cx| {
        close_a_tab(application, cx);
        press_mouse_at(REOPEN, cx);
    });
}

#[test]
fn the_main_button_of_the_strip_looks_as_accepted_when_it_is_pointed_at() {
    assert_looks_match("strip_pointed_at", |application, cx| {
        application.update(cx, |application, cx| {
            let version = "1.1.0".into();
            application.show_update(UpdateStage::Ready { version }, cx);
        });
        point_at(DOWNLOAD, cx);
    });
}

#[test]
fn the_red_button_of_a_question_looks_as_accepted_when_it_is_pointed_at() {
    assert_looks_match("question_pointed_at", |application, cx| {
        application.update(cx, Application::quit_when_agreed);
        point_at(QUIT_AND_STOP, cx);
    });
}

#[test]
fn the_choice_in_a_question_looks_as_accepted_when_it_is_pointed_at() {
    assert_looks_match("question_choice_pointed_at", |application, cx| {
        application.update(cx, |application, cx| {
            let pane = application.workspace().visible_panes()[1];
            application.close_when_agreed(ClosingTarget::Pane(pane), cx);
        });
        point_at(DONT_ASK_AGAIN, cx);
    });
}

#[test]
fn a_popup_looks_as_accepted_when_it_is_pointed_at() {
    assert_looks_match("popup_pointed_at", |application, cx| {
        receive_notices(application, cx);
        point_at(POPUP, cx);
    });
}

#[test]
fn a_menu_item_looks_as_accepted_when_it_is_pointed_at() {
    assert_looks_match("menu_pointed_at", |application, cx| {
        application.update(cx, |application, cx| {
            let tab = application.workspace().active_tab().unwrap().id;
            cx.emit(ApplicationEvent::MenuWanted(WantedMenu {
                kind: MenuKind::Tab(tab),
                position: point(px(160.0), px(80.0)),
            }));
        });
        point_at(RENAME, cx);
    });
}
