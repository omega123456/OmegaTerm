use gpui::TestAppContext;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

use super::sample_offers::{agents_from_many_projects, has_text, message};

#[gpui::test]
fn the_first_project_gets_pictures_and_the_others_one_line(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);

    agents_from_many_projects(&mut window, 4);

    assert!(window.is_on_screen("agent-card"));
    assert!(has_text(&mut window, "3 projects"));
}

#[gpui::test]
fn answering_one_project_does_not_show_the_next_ones_pictures(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    agents_from_many_projects(&mut window, 2);

    window.click("place-new_tab");

    assert!(!window.is_on_screen("agent-card"));
    assert!(window.is_on_screen("agents-in-one-line"));

    window.click("choose-place");
    assert!(window.is_on_screen("agent-card"));
}

#[gpui::test]
fn fifty_projects_get_one_small_card(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);

    agents_from_many_projects(&mut window, 50);

    assert!(has_text(&mut window, "50 agents from 50 projects"));
    assert!(!window.is_on_screen("place-new_tab"));
    assert!(!window.is_on_screen("agents-in-one-line"));

    window.click("not-now");
    assert_eq!(
        message(&window).unwrap(),
        "50 agents keep running under the bell"
    );
}

#[gpui::test]
fn typing_shrinks_several_projects_to_one_line(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    agents_from_many_projects(&mut window, 3);

    window.press("l");
    assert!(has_text(&mut window, "3 agents from 3 projects"));

    window.click("see-all-agents");
    assert!(window.is_on_screen("notice-list"));
    assert!(!window.is_on_screen("agents-in-one-line"));
}
