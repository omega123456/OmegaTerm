use std::time::Duration;

use gpui::TestAppContext;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::notices::{NoticeEvent, NoticeKind, NoticeRequest};
use omegaterm_engine::contract::requests::Request;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::notice_event;
use crate::support::window_tester::WindowTester;

const TIME_SHOWN: Duration = Duration::from_secs(7);
const ALMOST_THE_TIME_SHOWN: Duration = Duration::from_millis(6_900);

fn window_with_hidden_pane<'test>(cx: &'test mut TestAppContext) -> (WindowTester<'test>, PaneId) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.cx.update(|_, cx| cx.set_reduce_motion(true));
    let hidden_pane = window.focused_pane();
    window.change(|application, cx| application.open_default_tab(cx));
    (window, hidden_pane)
}

fn popup_of(pane: PaneId) -> String {
    format!("popup-{pane}")
}

#[gpui::test]
fn a_popup_names_the_agent_and_its_tab_and_opens_the_pane(cx: &mut TestAppContext) {
    let (mut window, hidden_pane) = window_with_hidden_pane(cx);

    window.receive(notice_event(hidden_pane, NoticeKind::NeedsYou));

    let name = "Claude Code needs an answer, Resize bug · main · 1m 47s";
    assert!(window.accessible("Button", name).is_some());

    window.click(&popup_of(hidden_pane));
    assert_eq!(window.focused_pane(), hidden_pane);
    assert!(!window.is_on_screen(&popup_of(hidden_pane)));
    let read = Request::Notices(NoticeRequest::MarkRead(hidden_pane));
    assert!(window.has_sent(|request| *request == read));
}

#[gpui::test]
fn a_popup_leaves_after_seven_seconds_but_not_while_pointed_at(cx: &mut TestAppContext) {
    let (mut window, hidden_pane) = window_with_hidden_pane(cx);
    window.receive(notice_event(hidden_pane, NoticeKind::Done));
    window.let_time_pass(ALMOST_THE_TIME_SHOWN);

    let place = window.place_of(&popup_of(hidden_pane));
    window
        .cx
        .simulate_mouse_move(place.center(), None, gpui::Modifiers::default());
    window.let_time_pass(TIME_SHOWN);
    assert!(window.is_on_screen(&popup_of(hidden_pane)));

    window
        .cx
        .simulate_mouse_move(gpui::Point::default(), None, gpui::Modifiers::default());
    window.let_time_pass(TIME_SHOWN);
    assert!(!window.is_on_screen(&popup_of(hidden_pane)));
}

#[gpui::test]
fn a_popup_stays_while_it_has_the_keyboard(cx: &mut TestAppContext) {
    let (mut window, hidden_pane) = window_with_hidden_pane(cx);
    window.receive(notice_event(hidden_pane, NoticeKind::Done));
    window.go_to_with_tab_key_from_tab_bar("Claude Code has finished, Resize bug · main · 1m 47s");

    window.let_time_pass(TIME_SHOWN * 2);
    assert!(window.is_on_screen(&popup_of(hidden_pane)));

    window.press("tab");
    window.let_time_pass(TIME_SHOWN);
    assert!(!window.is_on_screen(&popup_of(hidden_pane)));
}

#[gpui::test]
fn only_the_two_newest_popups_show(cx: &mut TestAppContext) {
    let (mut window, first) = window_with_hidden_pane(cx);
    let second = window.focused_pane();
    window.change(|application, cx| application.open_default_tab(cx));
    let third = window.focused_pane();
    window.change(|application, cx| application.open_default_tab(cx));

    for pane in [first, second, third] {
        window.receive(notice_event(pane, NoticeKind::Done));
    }

    assert!(!window.is_on_screen(&popup_of(first)));
    assert!(window.is_on_screen(&popup_of(second)));
    assert!(window.is_on_screen(&popup_of(third)));
}

#[gpui::test]
fn a_popup_leaves_when_its_pane_is_seen_or_closed(cx: &mut TestAppContext) {
    let (mut window, hidden_pane) = window_with_hidden_pane(cx);

    for event in [
        NoticeEvent::Read(hidden_pane),
        NoticeEvent::Removed(hidden_pane),
        NoticeEvent::AllRead,
    ] {
        window.receive(notice_event(hidden_pane, NoticeKind::Failed));
        assert!(window.is_on_screen(&popup_of(hidden_pane)));
        window.receive(Event::Notice(event));
        assert!(!window.is_on_screen(&popup_of(hidden_pane)));
    }
}

#[gpui::test]
fn an_agent_that_may_be_waiting_gets_no_popup(cx: &mut TestAppContext) {
    let (mut window, hidden_pane) = window_with_hidden_pane(cx);

    window.receive(notice_event(hidden_pane, NoticeKind::MayBeWaiting));

    assert!(!window.is_on_screen(&popup_of(hidden_pane)));
}

#[gpui::test]
fn popups_stay_beside_the_open_settings(cx: &mut TestAppContext) {
    let (mut window, hidden_pane) = window_with_hidden_pane(cx);
    window.receive(notice_event(hidden_pane, NoticeKind::NeedsYou));

    window.press("cmd-,");

    let popup = window.place_of(&popup_of(hidden_pane));
    let settings = window.place_of("settings-panel");
    assert!(popup.right() < settings.left());
}

#[gpui::test]
fn popups_and_settings_slide_in_unless_motion_is_reduced(cx: &mut TestAppContext) {
    let (mut window, hidden_pane) = window_with_hidden_pane(cx);
    window.cx.update(|_, cx| cx.set_reduce_motion(false));
    window.receive(notice_event(hidden_pane, NoticeKind::NeedsYou));
    window.press("cmd-,");
    let sliding_popup = window.place_of(&popup_of(hidden_pane));
    let sliding_settings = window.place_of("settings-panel");

    window.cx.update(|window, cx| {
        cx.set_reduce_motion(true);
        window.refresh();
    });
    window.cx.run_until_parked();

    assert!(sliding_popup.top() > window.place_of(&popup_of(hidden_pane)).top());
    assert!(sliding_settings.left() > window.place_of("settings-panel").left());
}
