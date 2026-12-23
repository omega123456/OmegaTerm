use gpui::{TestAppContext, point, px};
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::layout::TabBarLayout;
use omegaterm_engine::workspace::state::WIDEST_TAB_BAR;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

fn window_with_two_tabs(cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.change(Application::open_default_tab);
    window
}

#[gpui::test]
fn a_tab_is_dropped_before_another(cx: &mut TestAppContext) {
    let mut window = window_with_two_tabs(cx);
    let tabs = window.workspace().layout().tabs.clone();
    let target = window.place_of(&format!("tab-{}", tabs[0].id)).center();

    window.drag(&format!("tab-{}", tabs[1].id), target);

    let order: Vec<_> = window
        .workspace()
        .layout()
        .tabs
        .iter()
        .map(|tab| tab.id)
        .collect();
    assert_eq!(order, [tabs[1].id, tabs[0].id]);
}

#[gpui::test]
fn a_tab_is_dropped_into_a_group_and_groups_change_places(cx: &mut TestAppContext) {
    let mut window = window_with_two_tabs(cx);
    window.change(Application::add_group);
    window.change(Application::add_group);
    let groups = window.workspace().layout().groups.clone();
    let tab = window.shown_tab().id;
    let first_group = window.place_of(&format!("group-{}", groups[0].id)).center();

    window.drag(&format!("tab-{tab}"), first_group);
    assert_eq!(window.shown_tab().group, Some(groups[0].id));

    window.drag(&format!("group-{}", groups[1].id), first_group);
    assert_eq!(window.workspace().layout().groups[0].id, groups[1].id);
}

#[gpui::test]
fn the_edge_changes_the_width_within_its_limits(cx: &mut TestAppContext) {
    let mut window = window_with_two_tabs(cx);

    window.drag("tab-bar-edge", point(px(300.0), px(400.0)));
    assert!((window.workspace().layout().tab_bar.width - 300.0).abs() < f64::EPSILON);

    window.drag("tab-bar-edge", point(px(900.0), px(400.0)));
    let widest = TabBarLayout {
        width: WIDEST_TAB_BAR,
        ..window.workspace().layout().tab_bar
    };
    assert_eq!(window.workspace().layout().tab_bar, widest);
}
