use gpui::TestAppContext;
use omegaterm_app::application::starting::follow_keyboard_layout;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::remembered_state::RememberRequest;
use omegaterm_engine::contract::requests::Request;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

#[gpui::test]
fn the_first_start_copies_the_history_in_and_remembers_it(cx: &mut TestAppContext) {
    let setup = SampleSetup {
        is_first_start: true,
        ..SampleSetup::default()
    };
    let mut window = WindowTester::open(setup, cx);
    assert!(window.has_sent(|request| *request == Request::ImportHistory));

    window.receive(Event::HistoryImported { entries: 3 });

    let remembered = Request::Remember(RememberRequest::HistoryImported);
    assert!(window.has_sent(|request| *request == remembered));
}

#[gpui::test]
fn the_engine_learns_the_keyboard_layout(cx: &mut TestAppContext) {
    let window = WindowTester::open(SampleSetup::default(), cx);

    window
        .cx
        .update(|_, cx| follow_keyboard_layout(&window.application, cx));

    assert!(window.has_sent(|request| matches!(request, Request::UseKeyboardLayout(_))));
}

#[gpui::test]
fn later_starts_leave_the_history_alone(cx: &mut TestAppContext) {
    let window = WindowTester::open(SampleSetup::default(), cx);

    assert!(!window.has_sent(|request| *request == Request::ImportHistory));
}
