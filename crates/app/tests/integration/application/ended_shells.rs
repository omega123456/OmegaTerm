use gpui::TestAppContext;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::problems::Problem;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

#[gpui::test]
fn a_pane_closes_when_its_shell_ends(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let first_pane = window.focused_pane();
    window.split_to_the_right();
    let second_pane = window.focused_pane();

    window.receive(Event::Pane {
        pane: second_pane,
        event: PaneEvent::Closed,
    });

    assert_eq!(window.shown_tab().splits.pane_ids(), [first_pane]);
    assert!(window.has_keyboard_on("Terminal"));
}

#[gpui::test]
fn a_pane_whose_shell_never_started_stays_open(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();

    window.receive(Event::ProblemFound(Problem::ShellNotStarted {
        pane,
        reason: "zsh is not installed on this computer".into(),
    }));
    window.receive(Event::Pane {
        pane,
        event: PaneEvent::Closed,
    });

    assert_eq!(window.focused_pane(), pane);
}
