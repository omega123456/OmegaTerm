use gpui::TestAppContext;
use omegaterm_engine::contract::layout::TabIcon;
use omegaterm_engine::contract::shells::ShellId;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

fn window_with_two_tabs(cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    rename_shown_tab(&mut window, "first");
    window.click("new-terminal");
    rename_shown_tab(&mut window, "second");
    window
}

fn rename_shown_tab(window: &mut WindowTester<'_>, name: &str) {
    let tab = window.shown_tab().id;
    window.right_click(&format!("tab-{tab}"));
    window.choose_in_menu("Rename");
    window.cx.simulate_input(name);
    window.press("enter");
}

#[gpui::test]
fn renaming_from_the_context_menu_returns_the_keyboard_to_the_pane(cx: &mut TestAppContext) {
    let mut window = window_with_two_tabs(cx);

    assert_eq!(window.tab_names(), ["first", "second"]);
    assert!(window.has_keyboard_on("Terminal"));
}

#[gpui::test]
fn escape_keeps_the_old_name(cx: &mut TestAppContext) {
    let mut window = window_with_two_tabs(cx);
    let tab = window.shown_tab().id;

    window.click(&format!("tab-more-{tab}"));
    window.choose_in_menu("Rename");
    assert!(window.is_on_screen("name-field"));
    window.cx.simulate_input("unwanted");
    window.press("escape");

    assert_eq!(window.tab_names(), ["first", "second"]);
    assert!(window.has_keyboard_on("Terminal"));
}

#[gpui::test]
fn a_click_shows_a_tab(cx: &mut TestAppContext) {
    let mut window = window_with_two_tabs(cx);
    let first_tab = window.workspace().layout().tabs[0].id;

    window.click(&format!("tab-{first_tab}"));

    assert_eq!(window.shown_tab().name, "first");
    window.double_click(&format!("tab-{first_tab}"));
    assert!(!window.is_on_screen("name-field"));
    assert!(window.has_keyboard_on("Terminal"));
}

#[gpui::test]
fn the_menu_duplicates_moves_and_closes_a_tab(cx: &mut TestAppContext) {
    let mut window = window_with_two_tabs(cx);
    let tab = format!("tab-{}", window.shown_tab().id);

    window.right_click(&tab);
    window.choose_in_menu("Duplicate");
    assert_eq!(window.tab_names(), ["first", "second", "second copy"]);

    window.right_click(&tab);
    window.choose_in_menu("Move up");
    assert_eq!(window.tab_names(), ["second", "first", "second copy"]);

    window.right_click(&tab);
    window.choose_in_menu("Close tab");
    assert_eq!(window.tab_names(), ["first", "second copy"]);
}

#[gpui::test]
fn the_pill_reopens_a_closed_tab(cx: &mut TestAppContext) {
    let mut window = window_with_two_tabs(cx);
    let tab = format!("tab-{}", window.shown_tab().id);
    window.right_click(&tab);
    window.choose_in_menu("Close tab");
    assert!(window.accessible("Status", "Tab closed").is_some());

    window.click("reopen");

    assert_eq!(window.tab_names(), ["first", "second"]);
    assert!(window.accessible("Status", "Tab closed").is_none());
}

#[gpui::test]
fn an_icon_is_chosen_by_keyboard_and_reset_from_the_menu(cx: &mut TestAppContext) {
    let mut window = window_with_two_tabs(cx);
    let tab = format!("tab-{}", window.shown_tab().id);

    window.right_click(&tab);
    window.go_to_with_tab_key("prompt icon");
    window.press("right right enter");
    assert_eq!(window.shown_tab().icon, Some(TabIcon::Globe));
    assert!(window.has_keyboard_on("Terminal"));

    window.right_click(&tab);
    window.choose_in_menu("Pick the icon automatically");
    assert_eq!(window.shown_tab().icon, None);
}

#[gpui::test]
fn the_new_tab_menu_opens_the_chosen_shell(cx: &mut TestAppContext) {
    let mut window = window_with_two_tabs(cx);

    window.click("new-tab-menu");
    window.choose_in_menu("fish, Your own fish setup");

    let shown_tab = window.shown_tab();
    assert_eq!(window.tab_names().len(), 3);
    assert_eq!(shown_tab.splits.panes()[0].shell, ShellId::Fish);
}

#[gpui::test]
fn escape_closes_a_menu_and_returns_to_the_pane(cx: &mut TestAppContext) {
    let mut window = window_with_two_tabs(cx);

    window.click("new-tab-menu");
    assert!(window.accessible("Menu", "New tab").is_some());
    window.press("escape");

    assert!(window.accessible("Menu", "New tab").is_none());
    assert!(window.has_keyboard_on("Terminal"));
}
