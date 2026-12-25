mod sample_layouts;

use gpui::{App, Bounds, Entity, Pixels, Point, point, px, size};
use omegaterm_app::application::naming_layouts::LayoutSource;
use omegaterm_app::application::open_list::OpenList;
use omegaterm_app::application::state::Application;

use crate::scene::Scene;
use crate::support::{click_at, press_in_window};

use sample_layouts::{review_id, window_with_stored_layouts};

const LAYOUTS: Bounds<Pixels> = Bounds {
    origin: point(px(0.0), px(40.0)),
    size: size(px(340.0), px(430.0)),
};
const FIRST_LAYOUT: Point<Pixels> = point(px(200.0), px(122.0));
const SNAPSHOTS: Bounds<Pixels> = Bounds {
    origin: point(px(760.0), px(40.0)),
    size: size(px(340.0), px(550.0)),
};
const FIRST_SNAPSHOT: Point<Pixels> = point(px(950.0), px(220.0));
const NAME_QUESTION: Bounds<Pixels> = Bounds {
    origin: point(px(330.0), px(220.0)),
    size: size(px(440.0), px(220.0)),
};

fn scene_of(name: &'static str, area: Bounds<Pixels>) -> Scene {
    Scene {
        open: window_with_stored_layouts,
        ..Scene::of(name, area)
    }
}

fn open_list(list: OpenList, application: &Entity<Application>, cx: &mut App) {
    application.update(cx, |application, cx| {
        application.change_with(
            |workspace| workspace.with_loaded_from(Some(&review_id())),
            cx,
        );
    });
    application.update(cx, |application, cx| application.switch_list(list, cx));
}

#[test]
fn the_layouts_look_as_accepted() {
    scene_of("layouts_list", LAYOUTS).assert_matches_in_both_themes(|application, cx| {
        open_list(OpenList::Layouts, application, cx);
        click_at(FIRST_LAYOUT, cx);
    });
}

#[test]
fn the_snapshots_look_as_accepted() {
    scene_of("snapshots_list", SNAPSHOTS).assert_matches_in_both_themes(|application, cx| {
        open_list(OpenList::Snapshots, application, cx);
        click_at(FIRST_SNAPSHOT, cx);
    });
}

#[test]
fn the_question_for_a_name_looks_as_accepted_when_the_name_exists() {
    scene_of("layout_name", NAME_QUESTION).assert_matches(|application, cx| {
        application.update(cx, |application, cx| {
            application.ask_for_layout_name(LayoutSource::OpenTabs, cx);
        });
        press_in_window("r e v i e w enter", cx);
    });
}
