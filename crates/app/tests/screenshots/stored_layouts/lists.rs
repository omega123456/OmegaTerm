use gpui::{Context, Pixels, Point, point, px};
use omegaterm_app::application::open_list::OpenList;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::settings::{LookSettings, Settings, ThemeName};

use crate::sample_window::sample_window;
use crate::support::{Screen, assert_matches_accepted, click_at};

use super::sample_layouts::{review_id, window_with_stored_layouts};

const FIRST_LAYOUT: Point<Pixels> = point(px(200.0), px(122.0));
const FIRST_SNAPSHOT: Point<Pixels> = point(px(950.0), px(220.0));

fn light() -> Settings {
    with_look(LookSettings {
        theme: ThemeName::LIGHT_SYSTEM,
        ..LookSettings::default()
    })
}

fn twice_as_large() -> Settings {
    with_look(LookSettings {
        app_zoom: 200,
        ..LookSettings::default()
    })
}

fn with_look(look: LookSettings) -> Settings {
    Settings {
        look,
        ..Settings::default()
    }
}

fn use_review(application: &mut Application, cx: &mut Context<Application>) {
    application.change_with(
        |workspace| workspace.with_loaded_from(Some(&review_id())),
        cx,
    );
}

struct Picture {
    name: &'static str,
    settings: Settings,
    list: OpenList,
    opened_row: Option<Point<Pixels>>,
}

impl Picture {
    fn assert_matches(self) {
        let mut screen = Screen::new();
        let application = screen.update(|cx| window_with_stored_layouts(self.settings.clone(), cx));

        let screenshot = screen.show_main_window(&application, |cx| {
            application.update(cx, use_review);
            application.update(cx, |application, cx| application.switch_list(self.list, cx));
            self.opened_row
                .into_iter()
                .for_each(|position| click_at(position, cx));
        });

        assert_matches_accepted(self.name, &screenshot);
    }
}

#[test]
fn the_layouts_look_as_accepted() {
    Picture {
        name: "layouts_list",
        settings: Settings::default(),
        list: OpenList::Layouts,
        opened_row: Some(FIRST_LAYOUT),
    }
    .assert_matches();
}

#[test]
fn the_layouts_in_the_light_theme_look_as_accepted() {
    Picture {
        name: "layouts_list_light",
        settings: light(),
        list: OpenList::Layouts,
        opened_row: Some(FIRST_LAYOUT),
    }
    .assert_matches();
}

#[test]
fn the_layouts_at_200_percent_look_as_accepted() {
    Picture {
        name: "layouts_list_at_200",
        settings: twice_as_large(),
        list: OpenList::Layouts,
        opened_row: None,
    }
    .assert_matches();
}

#[test]
fn the_snapshots_look_as_accepted() {
    Picture {
        name: "snapshots_list",
        settings: Settings::default(),
        list: OpenList::Snapshots,
        opened_row: Some(FIRST_SNAPSHOT),
    }
    .assert_matches();
}

#[test]
fn the_snapshots_in_the_light_theme_look_as_accepted() {
    Picture {
        name: "snapshots_list_light",
        settings: light(),
        list: OpenList::Snapshots,
        opened_row: Some(FIRST_SNAPSHOT),
    }
    .assert_matches();
}

#[test]
fn the_snapshots_at_200_percent_look_as_accepted() {
    Picture {
        name: "snapshots_list_at_200",
        settings: twice_as_large(),
        list: OpenList::Snapshots,
        opened_row: None,
    }
    .assert_matches();
}

#[test]
fn an_empty_list_of_layouts_looks_as_accepted() {
    assert_empty_list_matches("layouts_list_empty", OpenList::Layouts);
}

#[test]
fn an_empty_list_of_snapshots_looks_as_accepted() {
    assert_empty_list_matches("snapshots_list_empty", OpenList::Snapshots);
}

fn assert_empty_list_matches(name: &str, list: OpenList) {
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(Settings::default(), cx));

    let screenshot = screen.show_main_window(&application, |cx| {
        application.update(cx, |application, cx| {
            application.switch_tab_bar(cx);
            application.switch_list(list, cx);
        });
    });

    assert_matches_accepted(name, &screenshot);
}
