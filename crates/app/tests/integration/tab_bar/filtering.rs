use gpui::TestAppContext;
use omegaterm_app::application::state::Application;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

fn window_with_named_tabs(cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.change(Application::add_group);
    let group = window.workspace().layout().groups[0].id;
    let first_tab = window.shown_tab().id;
    window.change(Application::open_default_tab);
    let second_tab = window.shown_tab().id;
    window.change(|application, cx| {
        application.change_with(
            |workspace| {
                workspace
                    .with_renamed_tab(first_tab, "Build")
                    .with_renamed_tab(second_tab, "Notes")
                    .with_tab_in_group(first_tab, Some(group))
                    .with_group_folded(group, true)
            },
            cx,
        );
    });
    window
}

#[gpui::test]
fn the_filter_shows_matching_tabs_even_in_a_folded_group(cx: &mut TestAppContext) {
    let mut window = window_with_named_tabs(cx);
    window.go_to_with_tab_key_from_tab_bar("Filter tabs");

    window.cx.simulate_input("buil");

    assert!(window.accessible("Tab", "Build, Idle").is_some());
    assert!(window.accessible("Tab", "Notes, Idle").is_none());
}

#[gpui::test]
fn a_filter_without_matches_can_be_cleared(cx: &mut TestAppContext) {
    let mut window = window_with_named_tabs(cx);
    window.go_to_with_tab_key_from_tab_bar("Filter tabs");

    window.cx.simulate_input("nothing like this");
    assert!(window.accessible("Tab", "Notes, Idle").is_none());
    window.go_to_with_tab_key("Clear");
    window.press("enter");

    assert!(window.accessible("Tab", "Notes, Idle").is_some());
}
