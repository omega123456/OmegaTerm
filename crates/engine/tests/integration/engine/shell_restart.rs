use omegaterm_engine::contract::activity::{ExitStatus, PaneActivity};
use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::input::NamedKey;
use omegaterm_engine::contract::shells::ShellId;

use super::pane_tester::{PaneTester, Plan};

#[test]
fn a_killed_shell_starts_again_on_enter() {
    let tester = PaneTester::start(Plan::for_shell(ShellId::Zsh));
    tester.wait_for_command_line();
    tester.enter("kill -9 $$");
    tester.wait_until("the pane says that its shell ended", |tester| {
        matches!(tester.activity(), PaneActivity::Ended(status) if status != ExitStatus::SUCCESS)
    });
    tester
        .wait_for_output("zsh was stopped by a signal (Killed: 9). Press Enter to start it again.");
    assert!(!tester.pane_events().contains(&PaneEvent::Closed));

    tester.press_named(NamedKey::Enter);
    tester.run("echo alive again");
    assert!(tester.output().contains("\nalive again\n"));
    assert!(tester.output().contains("kill -9"));
}
