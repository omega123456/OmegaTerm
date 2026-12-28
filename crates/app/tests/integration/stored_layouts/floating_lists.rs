use gpui::TestAppContext;
use omegaterm_app::application::open_list::OpenList;
use omegaterm_engine::contract::stored_layouts::Snapshots;

use super::support::{
    layout_with_tabs, open_row, saved, window_with_layouts, window_with_snapshots,
};

const LISTS: [&str; 4] = [
    "notice-list",
    "layouts-list",
    "snapshots-list",
    "command-palette-list",
];

#[gpui::test]
fn only_one_list_is_open_at_a_time(cx: &mut TestAppContext) {
    let mut window = window_with_snapshots(Snapshots::default(), cx);

    for (list, name) in [
        (OpenList::Notices, LISTS[0]),
        (OpenList::Layouts, LISTS[1]),
        (OpenList::Snapshots, LISTS[2]),
        (OpenList::CommandPalette, LISTS[3]),
        (OpenList::Notices, LISTS[0]),
    ] {
        window.change(|application, cx| application.switch_list(list, cx));
        let shown: Vec<&str> = LISTS
            .into_iter()
            .filter(|list| window.is_on_screen(list))
            .collect();
        assert_eq!(shown, [name]);
    }
}

#[gpui::test]
fn escape_and_the_close_button_close_a_list(cx: &mut TestAppContext) {
    let mut window = window_with_snapshots(Snapshots::default(), cx);

    for (button, list, close) in [
        ("show_layouts", LISTS[1], "close-layouts"),
        ("show_snapshots", LISTS[2], "close-snapshots"),
    ] {
        window.click(button);
        window.press("escape");
        assert!(!window.is_on_screen(list));
        assert!(window.has_keyboard_on("Terminal"));
        window.click(button);
        window.click(close);
        assert!(!window.is_on_screen(list));
    }
}

#[gpui::test]
fn a_layout_can_be_loaded_with_the_keyboard_alone(cx: &mut TestAppContext) {
    let layouts = vec![saved("review", layout_with_tabs(&["server"]))];
    let mut window = window_with_layouts(layouts, cx);

    window.go_to_with_tab_key_from_tab_bar("Layouts");
    window.press("enter");
    window.go_to_with_tab_key("review, 1 tab, 1 pane");
    window.press("enter");
    window.go_to_with_tab_key("Load review");
    window.press("enter");

    assert_eq!(window.tab_names(), ["server"]);
}

#[gpui::test]
fn a_filter_appears_when_there_are_many_layouts(cx: &mut TestAppContext) {
    let names: Vec<String> = (1..=9).map(|number| format!("layout-{number}")).collect();
    let layouts = names
        .iter()
        .map(|name| saved(name, layout_with_tabs(&["tab"])))
        .collect();
    let mut window = window_with_layouts(layouts, cx);
    window.click("show_layouts");

    window.go_to_with_tab_key("Filter layouts");
    window.cx.simulate_input("LAYOUT-7");
    window.cx.run_until_parked();

    assert!(window.is_on_screen("stored-layout-7"));
    assert!(!window.is_on_screen("stored-layout-1"));
}

#[gpui::test]
fn few_layouts_need_no_filter(cx: &mut TestAppContext) {
    let layouts = vec![saved("review", layout_with_tabs(&["tab"]))];
    let mut window = window_with_layouts(layouts, cx);

    window.click("show_layouts");

    assert!(window.accessible("TextInput", "Filter layouts").is_none());
}

#[gpui::test]
fn an_open_row_is_folded_by_a_second_click_and_by_closing_the_list(cx: &mut TestAppContext) {
    let layouts = vec![saved("review", layout_with_tabs(&["tab"]))];
    let mut window = window_with_layouts(layouts, cx);
    window.click("show_layouts");

    open_row(&mut window, "review");
    assert!(window.is_on_screen("load-layout"));
    open_row(&mut window, "review");
    assert!(!window.is_on_screen("load-layout"));

    open_row(&mut window, "review");
    window.press("escape");
    window.click("show_layouts");
    assert!(!window.is_on_screen("load-layout"));
}
