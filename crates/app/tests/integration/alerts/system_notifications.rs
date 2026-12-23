use gpui::TestAppContext;
use omegaterm_app::alerts::alert_centre::{open_tagged_pane, tag_of};
use omegaterm_app::alerts::permission::NotificationPermission;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::notices::{NoticeEvent, NoticeKind};

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::notice_event;
use crate::support::window_tester::WindowTester;

fn open_in_background<'test>(
    permission: NotificationPermission,
    cx: &'test mut TestAppContext,
) -> (WindowTester<'test>, PaneId) {
    let setup = SampleSetup {
        permission,
        ..SampleSetup::default()
    };
    let mut window = WindowTester::open(setup, cx);
    window.go_to_the_background();
    let pane = window.focused_pane();
    (window, pane)
}

#[gpui::test]
fn in_the_background_the_system_shows_the_notice(cx: &mut TestAppContext) {
    let (mut window, pane) = open_in_background(NotificationPermission::Allowed, cx);

    window.receive(notice_event(pane, NoticeKind::NeedsYou));

    let notifications = window.system.notifications();
    assert_eq!(notifications.len(), 1);
    assert_eq!(notifications[0].tag, tag_of(pane));
    assert_eq!(notifications[0].title, "Claude Code needs an answer");
    assert_eq!(notifications[0].body, "Resize bug · main");
    assert!(!window.is_on_screen(&format!("popup-{pane}")));
}

#[gpui::test]
fn the_icon_counts_unread_notices(cx: &mut TestAppContext) {
    let (mut window, pane) = open_in_background(NotificationPermission::Allowed, cx);

    window.receive(notice_event(pane, NoticeKind::Done));
    window.receive(notice_event(pane, NoticeKind::NeedsYou));
    assert_eq!(window.system.unread_count(), 1);

    window.receive(Event::Notice(NoticeEvent::Read(pane)));
    assert_eq!(window.system.unread_count(), 0);
    assert_eq!(window.system.dismissed(), [tag_of(pane)]);
}

#[gpui::test]
fn without_permission_only_the_count_and_the_list_remain(cx: &mut TestAppContext) {
    let (mut window, pane) = open_in_background(NotificationPermission::Denied, cx);

    window.receive(notice_event(pane, NoticeKind::NeedsYou));

    assert_eq!(window.system.notifications(), []);
    assert_eq!(window.system.unread_count(), 1);
}

#[gpui::test]
fn choosing_a_notification_opens_its_pane(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.change(|application, cx| application.open_default_tab(cx));
    let shown_pane = window.focused_pane();

    window.change(|application, cx| open_tagged_pane(application, "another-run", cx));
    assert_eq!(window.focused_pane(), shown_pane);

    window.change(|application, cx| open_tagged_pane(application, &tag_of(pane), cx));
    assert_eq!(window.focused_pane(), pane);
}
