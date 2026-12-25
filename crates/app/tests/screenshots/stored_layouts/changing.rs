use gpui::Context;
use omegaterm_app::application::bringing_layouts::WantedLayout;
use omegaterm_app::application::naming_layouts::LayoutSource;
use omegaterm_app::application::open_list::OpenList;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::settings::Settings;

use crate::support::{Screen, assert_matches_accepted, press_in_window};

use super::sample_layouts::{review_id, window_with_stored_layouts};

fn assert_window_matches(
    name: &str,
    change: impl FnOnce(&mut Application, &mut Context<Application>),
) {
    let mut screen = Screen::new();
    let application = screen.update(|cx| window_with_stored_layouts(Settings::default(), cx));

    let screenshot = screen.show_main_window(&application, |cx| {
        application.update(cx, |application, cx| {
            application.switch_list(OpenList::Layouts, cx);
            change(application, cx);
        });
    });

    assert_matches_accepted(name, &screenshot);
}

#[test]
fn the_question_before_loading_looks_as_accepted() {
    assert_window_matches("load_question", |application, cx| {
        application.bring_layout_when_agreed(WantedLayout::Saved(review_id()), cx);
    });
}

#[test]
fn the_question_before_deleting_looks_as_accepted() {
    assert_window_matches("delete_layout_question", |application, cx| {
        application.delete_layout_when_agreed(&review_id(), cx);
    });
}

#[test]
fn the_added_tabs_and_their_undo_look_as_accepted() {
    assert_window_matches("layout_tabs_added", |application, cx| {
        application.add_tabs_of_layout(&review_id(), cx);
    });
}

#[test]
fn the_question_for_a_name_looks_as_accepted() {
    assert_window_matches("layout_name", |application, cx| {
        application.ask_for_layout_name(LayoutSource::OpenTabs, cx);
    });
}

#[test]
fn a_name_that_exists_is_marked_as_accepted() {
    let mut screen = Screen::new();
    let application = screen.update(|cx| window_with_stored_layouts(Settings::default(), cx));

    let screenshot = screen.show_main_window(&application, |cx| {
        application.update(cx, |application, cx| {
            application.ask_for_layout_name(LayoutSource::OpenTabs, cx);
        });
        press_in_window("r e v i e w enter", cx);
    });

    assert_matches_accepted("layout_name_taken", &screenshot);
}
