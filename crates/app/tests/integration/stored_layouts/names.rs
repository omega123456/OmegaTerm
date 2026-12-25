use gpui::TestAppContext;
use omegaterm_engine::contract::layout::Layout;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::contract::stored_layouts::LayoutsRequest;

use crate::support::window_tester::WindowTester;

use super::support::{
    has_sent_layouts, id, last_saved, layout_with_tabs, open_row, saved, window_with_layouts,
};

const SUGGESTED_NAME: &str = "Layout, 25 Dec 14:20";

fn window_with<'app>(names: &[&str], cx: &'app mut TestAppContext) -> WindowTester<'app> {
    let layouts = names
        .iter()
        .map(|name| saved(name, layout_with_tabs(&[name])))
        .collect();
    let mut window = window_with_layouts(layouts, cx);
    window.click("show_layouts");
    window
}

fn has_saved_anything(window: &WindowTester<'_>) -> bool {
    window.has_sent(|request| matches!(request, Request::Layouts(_)))
}

#[gpui::test]
fn enter_saves_under_the_suggested_name(cx: &mut TestAppContext) {
    let mut window = window_with(&[], cx);

    window.click("save-layout");
    assert!(window.accessible("Dialog", "Save layout").is_some());
    window.press("enter");

    let saved = last_saved(&window).unwrap();
    assert_eq!(saved.name, SUGGESTED_NAME);
    assert_eq!(saved.id, id("layout-25-dec-14-20"));
    assert_eq!(
        window.workspace().layout().loaded_from,
        Some(id("layout-25-dec-14-20"))
    );
    assert!(window.is_on_screen("layouts-list"));
    assert!(!window.is_on_screen("layout-name"));
}

#[gpui::test]
fn a_typed_name_replaces_the_suggested_one(cx: &mut TestAppContext) {
    let mut window = window_with(&[], cx);

    window.click("save-layout");
    window.cx.simulate_input("Größe: A/B");
    window.click("save-name");

    let saved = last_saved(&window).unwrap();
    assert_eq!(saved.name, "Größe: A/B");
    assert_eq!(saved.id, id("gr-e-a-b"));
}

#[gpui::test]
fn an_empty_name_means_the_suggested_one(cx: &mut TestAppContext) {
    let mut window = window_with(&[], cx);

    window.click("save-layout");
    window.press("backspace enter");

    assert_eq!(last_saved(&window).unwrap().name, SUGGESTED_NAME);
}

#[gpui::test]
fn a_name_that_exists_is_replaced_only_after_a_second_press(cx: &mut TestAppContext) {
    let mut window = window_with(&["Review"], cx);

    window.click("save-layout");
    window.cx.simulate_input("review");
    window.press("enter");
    assert!(window.is_on_screen("name-is-taken"));
    assert!(!has_saved_anything(&window));

    window.press("enter");
    assert_eq!(last_saved(&window).unwrap().id, id("Review"));
}

#[gpui::test]
fn typing_another_name_takes_the_warning_away(cx: &mut TestAppContext) {
    let mut window = window_with(&["Review"], cx);
    window.click("save-layout");
    window.cx.simulate_input("Review");
    window.press("enter");

    window.cx.simulate_input(" 2");
    window.cx.run_until_parked();
    assert!(!window.is_on_screen("name-is-taken"));
    window.press("enter");

    assert_eq!(last_saved(&window).unwrap().id, id("review-2"));
}

#[gpui::test]
fn escape_and_cancel_save_nothing(cx: &mut TestAppContext) {
    let mut window = window_with(&[], cx);

    window.click("save-layout");
    window.press("escape");
    assert!(!window.is_on_screen("layout-name"));
    window.click("save-layout");
    window.click("Cancel");

    assert!(!window.is_on_screen("layout-name"));
    assert!(!has_saved_anything(&window));
    assert!(window.is_on_screen("layouts-list"));
}

#[gpui::test]
fn shortcuts_rest_while_a_name_is_typed(cx: &mut TestAppContext) {
    let mut window = window_with(&[], cx);
    window.click("save-layout");

    window.press_shortcut(ShortcutAction::NewTerminal);

    assert_eq!(window.workspace().layout().tabs.len(), 1);
}

#[gpui::test]
fn a_layout_is_renamed_in_its_row(cx: &mut TestAppContext) {
    let mut window = window_with(&["review"], cx);
    open_row(&mut window, "review");

    window.click("rename-layout");
    window.cx.simulate_input("Morning");
    window.press("enter");

    let rename = LayoutsRequest::Rename {
        id: id("review"),
        name: "Morning".into(),
    };
    assert!(has_sent_layouts(&window, &rename));
    assert!(window.is_on_screen("layouts-list"));
}

#[gpui::test]
fn escape_keeps_the_old_name_and_the_list_open(cx: &mut TestAppContext) {
    let mut window = window_with(&["review"], cx);
    open_row(&mut window, "review");

    window.click("rename-layout");
    window.cx.simulate_input("Morning");
    window.press("escape");

    assert!(!has_saved_anything(&window));
    assert!(window.is_on_screen("layouts-list"));
    assert!(window.is_on_screen("stored-review"));
}

#[gpui::test]
fn two_layouts_never_get_the_same_name(cx: &mut TestAppContext) {
    let mut window = window_with(&["review", "release"], cx);
    open_row(&mut window, "review");

    window.click("rename-layout");
    window.cx.simulate_input("RELEASE");
    window.press("enter");

    assert!(!has_saved_anything(&window));
    let note = "There is already a layout called \"release\".";
    assert!(window.accessible("Status", note).is_some());
}

#[gpui::test]
fn deleting_asks_first_and_leaves_the_open_tabs(cx: &mut TestAppContext) {
    let mut window = window_with(&["review"], cx);
    open_row(&mut window, "review");
    window.click("load-layout");
    window.click("show_layouts");
    open_row(&mut window, "review");

    window.click("delete-layout");
    assert!(
        window
            .accessible("AlertDialog", "Delete \"review\"?")
            .is_some()
    );
    window.click("Delete");

    assert!(has_sent_layouts(
        &window,
        &LayoutsRequest::Delete(id("review"))
    ));
    assert_eq!(window.tab_names(), ["review"]);
    let layout: Layout = window.workspace().layout().clone();
    assert_eq!(layout.loaded_from, None);
}
