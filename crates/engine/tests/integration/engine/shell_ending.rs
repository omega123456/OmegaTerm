use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::problems::Problem;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::shells::{Platform, ShellId};

use super::pane_tester::{PaneTester, Plan};

fn waiting_pane() -> PaneTester {
    let shell = ShellId::system_default(Platform::current());
    let tester = PaneTester::start(Plan::for_shell(shell));
    tester.wait_for_command_line();
    tester
}

fn is_closed(tester: &PaneTester) -> bool {
    tester.pane_events().contains(&PaneEvent::Closed)
}

#[test]
fn leaving_the_shell_closes_the_pane() {
    let tester = waiting_pane();
    tester.enter("exit 3");
    tester.wait_until("the pane is closed", is_closed);
}

#[test]
fn control_d_on_an_empty_line_leaves_the_shell() {
    let tester = waiting_pane();
    tester.press_control('d');
    tester.wait_until("the pane is closed", is_closed);
}

#[test]
fn a_missing_shell_is_reported() {
    let shell_of_the_other_system = match Platform::current() {
        Platform::Mac => ShellId::Cmd,
        Platform::Windows => ShellId::Zsh,
    };
    let tester = PaneTester::start(Plan::for_shell(shell_of_the_other_system));
    tester.wait_until("the pane is closed", is_closed);
    let is_reported = tester.events().iter().any(|event| {
        matches!(event, Event::ProblemFound(Problem::ShellNotStarted { reason, .. })
            if reason.ends_with("is not installed on this computer"))
    });
    assert!(is_reported);
}

#[test]
fn stopping_everything_is_reported_once_all_panes_are_closed() {
    let tester = waiting_pane();
    tester.engine.request(Request::StopAllPanes);
    tester.wait_until("everything has stopped", |tester| {
        tester.events().last() == Some(&Event::AllPanesStopped)
    });
    assert!(is_closed(&tester));
}
