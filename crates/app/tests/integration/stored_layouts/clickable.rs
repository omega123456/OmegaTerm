use gpui::TestAppContext;
use jiff::civil::datetime;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::stored_layouts::{Replacement, Snapshots, WayBack};

use crate::support::clickable::{Clickable, assert_all_show_that_they_can_be_clicked};
use crate::support::window_tester::{AccessibleElement, WindowTester};

use super::support::{layout_with_tabs, open_row, saved, snapshot, window_with_layouts};

fn window_with_both(cx: &mut TestAppContext) -> WindowTester<'_> {
    let layouts = vec![saved("review", layout_with_tabs(&["server"]))];
    let mut window = window_with_layouts(layouts, cx);
    let taken = datetime(2026, 12, 25, 9, 5, 0, 0);
    window.receive(Event::SnapshotsChanged(Snapshots {
        manual: vec![snapshot(taken, layout_with_tabs(&["manual"]))],
        daily: Vec::new(),
        way_back: Some(WayBack {
            replacement: Replacement::Restored,
            layout: layout_with_tabs(&["before"]),
        }),
    }));
    window.cx.update(|_, cx| cx.set_reduce_motion(true));
    window
}

fn assert_list_reacts(window: &mut WindowTester<'_>, expected: &[&str]) {
    let clickables: Vec<Clickable> = Clickable::all_in_window(window.cx)
        .into_iter()
        .filter(|clickable| expected.contains(&clickable.selector()))
        .collect();
    assert_eq!(clickables.len(), expected.len(), "{clickables:#?}");
    assert_all_show_that_they_can_be_clicked(&clickables, window.cx);
}

fn assert_everything_has_a_name(window: &mut WindowTester<'_>) {
    let nameless: Vec<AccessibleElement> = window
        .accessible_elements()
        .into_iter()
        .filter(|element| element.can_be_used() && element.label().is_empty())
        .collect();
    assert!(nameless.is_empty(), "{nameless:?}");
}

#[gpui::test]
fn everything_in_the_list_of_layouts_shows_that_it_can_be_clicked(cx: &mut TestAppContext) {
    let mut window = window_with_both(cx);
    window.click("show_layouts");
    open_row(&mut window, "review");

    assert_everything_has_a_name(&mut window);
    assert_list_reacts(
        &mut window,
        &[
            "save-layout",
            "close-layouts",
            "stored-review",
            "load-layout",
            "add-layout-tabs",
            "rename-layout",
            "delete-layout",
        ],
    );
}

#[gpui::test]
fn everything_in_the_list_of_snapshots_shows_that_it_can_be_clicked(cx: &mut TestAppContext) {
    let mut window = window_with_both(cx);
    window.click("show_snapshots");
    open_row(&mut window, "2026-12-25T09:05:00");

    assert_everything_has_a_name(&mut window);
    assert_list_reacts(
        &mut window,
        &[
            "take-snapshot",
            "close-snapshots",
            "go-back",
            "stored-2026-12-25T09:05:00",
            "restore-snapshot",
            "keep-snapshot",
        ],
    );
}

#[gpui::test]
fn the_buttons_of_the_name_question_and_the_undo_show_that_they_can_be_clicked(
    cx: &mut TestAppContext,
) {
    let mut window = window_with_both(cx);
    window.click("show_layouts");
    window.click("save-layout");
    assert_list_reacts(&mut window, &["Cancel", "save-name"]);

    window.press("escape");
    open_row(&mut window, "review");
    window.click("add-layout-tabs");
    assert_list_reacts(&mut window, &["undo-layout-change"]);
}
