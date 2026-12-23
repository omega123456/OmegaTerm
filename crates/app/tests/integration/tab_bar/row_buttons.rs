use gpui::TestAppContext;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::layout::Tab;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::{Hand, WindowTester};

fn window_with_a_hidden_tab_of_two_panes(cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.split_to_the_right();
    window.change(Application::open_default_tab);
    window
}

fn first_tab(window: &WindowTester<'_>) -> Tab {
    window.workspace().layout().tabs[0].clone()
}

#[gpui::test]
fn the_three_dots_of_a_tab_open_its_menu_and_nothing_else(cx: &mut TestAppContext) {
    let mut window = window_with_a_hidden_tab_of_two_panes(cx);
    let shown_tab = window.shown_tab().id;
    let hidden_tab = first_tab(&window).id;

    for tab in [shown_tab, hidden_tab] {
        for hand in Hand::ALL {
            window.click_with(hand, &format!("tab-more-{tab}"));

            assert!(window.is_menu_open("Tab"));
            assert_eq!(window.shown_tab().id, shown_tab);
            window.press("escape");
            assert!(!window.is_menu_open("Tab"));
        }
    }
}

#[gpui::test]
fn the_three_dots_of_a_group_open_its_menu_without_folding_it(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.change(Application::add_group);
    let group = window.workspace().layout().groups[0].clone();

    for hand in Hand::ALL {
        window.click_with(hand, &format!("group-more-{}", group.id));

        assert!(window.is_menu_open("Group"));
        assert_eq!(window.workspace().layout().groups[0], group);
        window.press("escape");
    }
}

#[gpui::test]
fn the_unfold_button_lists_the_panes_without_showing_the_tab(cx: &mut TestAppContext) {
    let mut window = window_with_a_hidden_tab_of_two_panes(cx);
    let shown_tab = window.shown_tab().id;
    let hidden_tab = first_tab(&window);
    let first_pane_row = format!("pane-row-{}", hidden_tab.focused_pane);

    for hand in Hand::ALL {
        let was_listed = window.is_on_screen(&first_pane_row);
        window.click_with(hand, &format!("unfold-{}", hidden_tab.id));

        assert_ne!(window.is_on_screen(&first_pane_row), was_listed);
        assert_eq!(window.shown_tab().id, shown_tab);
    }
}
