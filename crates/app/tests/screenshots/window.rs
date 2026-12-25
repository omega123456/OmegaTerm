use gpui::{Bounds, Pixels, Point, point, px, size};
use omegaterm_app::application::events::{ApplicationEvent, MenuKind, WantedMenu};
use omegaterm_app::application::state::Application;
use omegaterm_app::window::update_stage::UpdateStage;

use crate::scene::Scene;
use crate::support::{point_at, press_in_window};

const MENU: Bounds<Pixels> = Bounds {
    origin: point(px(150.0), px(70.0)),
    size: size(px(310.0), px(460.0)),
};
const RENAME: Point<Pixels> = point(px(260.0), px(100.0));
const QUESTION: Bounds<Pixels> = Bounds {
    origin: point(px(330.0), px(110.0)),
    size: size(px(440.0), px(440.0)),
};
const QUIT_AND_STOP: Point<Pixels> = point(px(683.0), px(503.0));
const STRIP: Bounds<Pixels> = Bounds {
    origin: point(px(0.0), px(570.0)),
    size: size(px(260.0), px(90.0)),
};
const RESTART: Point<Pixels> = point(px(86.0), px(634.0));
const OFFER_TO_REOPEN: Bounds<Pixels> = Bounds {
    origin: point(px(450.0), px(590.0)),
    size: size(px(200.0), px(70.0)),
};
const REOPEN: Point<Pixels> = point(px(612.0), px(626.0));

#[test]
fn a_menu_looks_as_accepted() {
    Scene::of("menu", MENU).assert_matches_in_both_themes(|application, cx| {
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

#[test]
fn a_question_looks_as_accepted() {
    Scene::of("question", QUESTION).assert_matches_in_both_themes(|application, cx| {
        application.update(cx, Application::quit_when_agreed);
        point_at(QUIT_AND_STOP, cx);
    });
}

#[test]
fn a_notice_in_the_strip_looks_as_accepted() {
    Scene::of("notice_strip", STRIP).assert_matches_in_both_themes(|application, cx| {
        application.update(cx, |application, cx| {
            let version = "1.1.0".into();
            application.show_update(UpdateStage::Ready { version }, cx);
        });
        point_at(RESTART, cx);
    });
}

#[test]
fn the_offer_to_reopen_looks_as_accepted() {
    let scene = Scene::of("offer_to_reopen", OFFER_TO_REOPEN);
    scene.assert_matches_in_both_themes(|application, cx| {
        application.update(cx, Application::open_default_tab);
        press_in_window("cmd-w", cx);
        point_at(REOPEN, cx);
    });
}
