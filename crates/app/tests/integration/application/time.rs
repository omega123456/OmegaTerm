use gpui::TestAppContext;
use omegaterm_app::application::arc_turn::ArcTurn;
use omegaterm_engine::contract::agents::AgentStatus;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{agent_event, running_event};
use crate::support::window_tester::WindowTester;

const SEVERAL_STEPS: std::time::Duration = std::time::Duration::from_millis(350);

fn arc_after_a_moment(window: &mut WindowTester<'_>) -> ArcTurn {
    window.cx.executor().advance_clock(SEVERAL_STEPS);
    window.cx.run_until_parked();
    window
        .application
        .read_with(window.cx, |application, _| application.arc_turn())
}

fn is_animating(window: &WindowTester<'_>) -> bool {
    window
        .application
        .read_with(window.cx, |application, _| application.is_animating())
}

#[gpui::test]
fn the_arc_turns_while_something_works(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.receive(running_event(pane, "cargo build"));

    assert_ne!(arc_after_a_moment(&mut window), ArcTurn::STILL);
}

#[gpui::test]
fn nothing_moves_with_reduced_motion(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.cx.update(|_, cx| cx.set_reduce_motion(true));
    let pane = window.focused_pane();
    window.receive(agent_event(pane, AgentStatus::Working));

    assert_eq!(arc_after_a_moment(&mut window), ArcTurn::STILL);
    assert!(!is_animating(&window));
}

#[gpui::test]
fn no_timer_runs_while_every_pane_is_idle(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.receive(running_event(pane, "cargo build"));
    assert!(is_animating(&window));

    window.receive(omegaterm_engine::contract::events::Event::Pane {
        pane,
        event: omegaterm_engine::contract::events::PaneEvent::ActivityChanged(
            omegaterm_engine::contract::activity::PaneActivity::WaitingForCommand,
        ),
    });

    assert!(!is_animating(&window));
}
