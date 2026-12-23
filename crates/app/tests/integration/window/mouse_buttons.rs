use gpui::TestAppContext;
use omegaterm_app::application::events::ApplicationEvent;
use omegaterm_app::window::update_stage::{UpdateRequest, UpdateStage};
use omegaterm_engine::contract::notices::NoticeKind;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::notice_event;
use crate::support::window_tester::{Hand, WindowTester};

fn window_without_motion(cx: &mut TestAppContext) -> WindowTester<'_> {
    let window = WindowTester::open(SampleSetup::default(), cx);
    window.cx.update(|_, cx| cx.set_reduce_motion(true));
    window
}

#[gpui::test]
fn the_buttons_of_the_title_bar_work(cx: &mut TestAppContext) {
    let mut window = window_without_motion(cx);

    for hand in Hand::ALL {
        window.click_with(hand, "settings");
        assert!(window.is_on_screen("settings-panel"));
        window.click_with(hand, "settings");
        assert!(!window.is_on_screen("settings-panel"));
    }
}

#[gpui::test]
fn the_settings_panel_closes_with_its_button(cx: &mut TestAppContext) {
    let mut window = window_without_motion(cx);

    for hand in Hand::ALL {
        window.press("cmd-,");
        window.click_with(hand, "close-settings");
        assert!(!window.is_on_screen("settings-panel"));
    }
}

#[gpui::test]
fn the_bell_opens_the_list_and_its_button_closes_it(cx: &mut TestAppContext) {
    let mut window = window_without_motion(cx);

    for hand in Hand::ALL {
        window.click_with(hand, "notifications");
        assert!(window.is_on_screen("notice-list"));
        window.click_with(hand, "close-notifications");
        assert!(!window.is_on_screen("notice-list"));
    }
}

#[gpui::test]
fn the_buttons_beside_the_filter_open_a_terminal_and_the_shell_chooser(cx: &mut TestAppContext) {
    let mut window = window_without_motion(cx);

    for hand in Hand::ALL {
        let tabs_before = window.tab_names().len();
        window.click_with(hand, "new-terminal");
        assert_eq!(window.tab_names().len(), tabs_before + 1);

        window.click_with(hand, "new-tab-menu");
        assert!(window.is_menu_open("New tab"));
        window.press("escape");
    }
}

#[gpui::test]
fn a_popup_opens_its_pane_while_the_hand_moves(cx: &mut TestAppContext) {
    let mut window = window_without_motion(cx);
    let hidden_pane = window.focused_pane();
    window.click("new-terminal");
    window.receive(notice_event(hidden_pane, NoticeKind::NeedsYou));

    window.click_with(Hand::Moving, &format!("popup-{hidden_pane}"));

    assert_eq!(window.focused_pane(), hidden_pane);
    assert!(!window.is_on_screen(&format!("popup-{hidden_pane}")));
}

#[gpui::test]
fn a_button_of_the_strip_works_while_the_hand_moves(cx: &mut TestAppContext) {
    let mut window = window_without_motion(cx);
    let version = "0.4.0".to_owned();
    window
        .change(|application, cx| application.show_update(UpdateStage::Available { version }, cx));

    window.click_with(Hand::Moving, "Download");

    let wanted = ApplicationEvent::UpdateWanted(UpdateRequest::Download);
    assert!(window.events().contains(&wanted));
}
