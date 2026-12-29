use gpui::{TestAppContext, point, px};
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::layout::{GROUP_COLOURS, Group};

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::agent_event;
use crate::support::window_tester::WindowTester;

fn window_with_a_group(cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let tab = format!("tab-{}", window.shown_tab().id);
    window.right_click(&tab);
    window.choose_in_menu("Move to a new group");
    window
}

fn only_group(window: &WindowTester<'_>) -> Group {
    window.workspace().layout().groups[0].clone()
}

#[gpui::test]
fn a_tab_moves_into_a_new_group_and_out_again(cx: &mut TestAppContext) {
    let mut window = window_with_a_group(cx);
    let group = only_group(&window);
    assert_eq!(window.shown_tab().group, Some(group.id));

    let tab = format!("tab-{}", window.shown_tab().id);
    window.right_click(&tab);
    window.choose_in_menu("Take out of the group");

    assert_eq!(window.shown_tab().group, None);
}

#[gpui::test]
fn dropping_below_the_rows_ungroups_the_only_tab(cx: &mut TestAppContext) {
    const BLANK_AREA_Y: f32 = 400.0;
    let mut window = window_with_a_group(cx);
    let tab = window.shown_tab().id;
    let selector = format!("tab-{tab}");
    let center = window.place_of(&selector).center();
    assert_eq!(window.shown_tab().group, Some(only_group(&window).id));

    window.drag(&selector, point(center.x, px(BLANK_AREA_Y)));

    assert_eq!(window.shown_tab().id, tab);
    assert_eq!(window.shown_tab().group, None);
}

#[gpui::test]
fn a_click_folds_a_group_which_then_shows_its_most_urgent_status(cx: &mut TestAppContext) {
    let mut window = window_with_a_group(cx);
    let group = only_group(&window);
    let tab = format!("tab-{}", window.shown_tab().id);
    let pane = window.focused_pane();
    window.receive(agent_event(pane, AgentStatus::NeedsYou));

    window.click(&format!("group-{}", group.id));
    assert!(!window.is_on_screen(&tab));
    let folded = window.accessible("Button", "New group, 1 tab, Needs you");
    assert_eq!(folded.unwrap().state("expanded"), false);

    window.click(&format!("group-{}", group.id));
    assert!(window.is_on_screen(&tab));
}

#[gpui::test]
fn fast_clicks_only_fold_and_unfold_a_group(cx: &mut TestAppContext) {
    let mut window = window_with_a_group(cx);
    let group = only_group(&window);
    let header = format!("group-{}", group.id);

    window.double_click(&header);
    assert!(!only_group(&window).is_folded);
    assert!(!window.is_on_screen("name-field"));

    window.double_click(&header);
    window.click(&header);
    assert!(only_group(&window).is_folded);
    assert!(!window.is_on_screen("name-field"));
}

#[gpui::test]
fn a_group_is_renamed_from_its_menu(cx: &mut TestAppContext) {
    let mut window = window_with_a_group(cx);
    let group = only_group(&window);

    window.right_click(&format!("group-{}", group.id));
    window.choose_in_menu("Rename");
    window.cx.simulate_input("Servers");
    window.press("enter");

    assert_eq!(only_group(&window).name, "Servers");
}

#[gpui::test]
fn the_menu_recolours_duplicates_and_removes_a_group(cx: &mut TestAppContext) {
    let mut window = window_with_a_group(cx);
    let group = format!("group-{}", only_group(&window).id);

    window.right_click(&group);
    window.go_to_with_tab_key("Colour 3");
    window.press("enter");
    assert_eq!(only_group(&window).colour, GROUP_COLOURS[2]);

    window.right_click(&group);
    window.choose_in_menu("New tab in this group");
    assert_eq!(window.shown_tab().group, Some(only_group(&window).id));

    window.right_click(&group);
    window.choose_in_menu("Duplicate");
    assert_eq!(window.workspace().layout().groups.len(), 2);
    assert_eq!(window.tab_names().len(), 4);

    window.right_click(&group);
    window.choose_in_menu("Remove the group, keep its tabs");
    assert_eq!(window.workspace().layout().groups.len(), 1);
    assert_eq!(window.tab_names().len(), 4);
}
