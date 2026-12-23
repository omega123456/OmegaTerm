use gpui::TestAppContext;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::notices::{NoticeEvent, NoticeKind, NoticeRequest};
use omegaterm_engine::contract::requests::Request;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::notice_event;
use crate::support::window_tester::WindowTester;

struct ThreePanes {
    failed: PaneId,
    may_be_waiting: PaneId,
}

fn open_with_two_notices(window: &mut WindowTester<'_>) -> ThreePanes {
    let failed = window.focused_pane();
    window.change(|application, cx| application.open_default_tab(cx));
    let may_be_waiting = window.focused_pane();
    window.change(|application, cx| application.open_default_tab(cx));
    window.receive(notice_event(failed, NoticeKind::Failed));
    window.receive(notice_event(may_be_waiting, NoticeKind::MayBeWaiting));
    ThreePanes {
        failed,
        may_be_waiting,
    }
}

fn is_listed(window: &mut WindowTester<'_>, pane: PaneId) -> bool {
    window.is_on_screen(&format!("notice-{pane}"))
}

#[gpui::test]
fn the_list_shows_every_notice_and_can_be_filtered(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let panes = open_with_two_notices(&mut window);

    window.click("notifications");
    assert!(is_listed(&mut window, panes.failed));
    assert!(is_listed(&mut window, panes.may_be_waiting));

    window.click("Notifications shown: Unread");
    assert!(is_listed(&mut window, panes.failed));
    assert!(!is_listed(&mut window, panes.may_be_waiting));

    window.click("Notifications shown: Failed");
    assert!(is_listed(&mut window, panes.failed));
}

#[gpui::test]
fn the_bell_counts_only_unread_notices(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let panes = open_with_two_notices(&mut window);

    let unread = "Notifications, 1 unread (Cmd+I)";
    assert!(window.accessible("Button", unread).is_some());

    window.receive(Event::Notice(NoticeEvent::Read(panes.failed)));
    let nothing_unread = "Notifications (Cmd+I)";
    assert!(window.accessible("Button", nothing_unread).is_some());
}

#[gpui::test]
fn choosing_a_notice_opens_its_pane_and_closes_the_list(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let panes = open_with_two_notices(&mut window);
    window.click("notifications");

    window.click(&format!("notice-{}", panes.failed));

    assert_eq!(window.focused_pane(), panes.failed);
    assert!(!window.is_on_screen("notice-list"));
    assert!(window.has_keyboard_on("Terminal"));
}

#[gpui::test]
fn the_list_works_with_the_keyboard_alone(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let panes = open_with_two_notices(&mut window);

    window.press("cmd-i");
    window.go_to_with_tab_key("Mark all read");
    window.press("enter");
    let all_read = Request::Notices(NoticeRequest::MarkAllRead);
    assert!(window.has_sent(|request| *request == all_read));

    window.press("escape");
    assert!(!window.is_on_screen("notice-list"));
    assert!(window.has_keyboard_on("Terminal"));
    assert_ne!(window.focused_pane(), panes.failed);
}

#[gpui::test]
fn a_click_beside_the_list_closes_it(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.click("notifications");
    assert!(window.is_on_screen("notice-list"));

    let beside =
        window.place_of("panes").bottom_right() - gpui::point(gpui::px(9.0), gpui::px(9.0));
    window.cx.simulate_click(beside, gpui::Modifiers::default());

    assert!(!window.is_on_screen("notice-list"));
}

#[gpui::test]
fn a_closed_pane_leaves_the_list(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.change(|application, cx| application.open_default_tab(cx));
    window.receive(notice_event(pane, NoticeKind::Done));

    window.receive(Event::Pane {
        pane,
        event: omegaterm_engine::contract::events::PaneEvent::Closed,
    });
    window.click("notifications");

    assert!(!is_listed(&mut window, pane));
    assert_eq!(window.system.unread_count(), 0);
}
