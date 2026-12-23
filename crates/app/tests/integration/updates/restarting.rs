use gpui::TestAppContext;
use omegaterm_app::application::events::ApplicationEvent;
use omegaterm_app::window::update_stage::UpdateRequest;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::requests::Request;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

#[gpui::test]
fn every_pane_stops_before_the_app_restarts(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let mut restart = window.cx.expect_restart();

    window.change(|application, cx| application.answer_update(UpdateRequest::Restart, cx));
    assert!(window.has_sent(|request| *request == Request::StopAllPanes));
    assert!(restart.try_recv().unwrap().is_none());

    window.receive(Event::AllPanesStopped);
    assert!(window.events().contains(&ApplicationEvent::ReadyToRestart));
    assert!(!window.events().contains(&ApplicationEvent::ReadyToQuit));
    assert!(restart.try_recv().unwrap().is_some());
}
