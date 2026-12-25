use std::fs;

use omegaterm_engine::contract::activity::{ExitStatus, PaneActivity};
use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::input::NamedKey;
use omegaterm_engine::contract::shells::ShellId;

use super::pane_tester::{PaneTester, Plan};

#[test]
fn a_question_from_a_startup_file_can_be_answered() {
    let tester = PaneTester::start(Plan {
        prepare_home: |home| {
            let question = "read 'answer?Update now? '\necho got $answer\n";
            fs::write(home.join(".zshrc"), question).unwrap();
        },
        ..Plan::for_shell(ShellId::Zsh)
    });
    tester.enter("later");
    tester.wait_for_output("Update now? later\ngot later\n");
    tester.wait_for_command_line();
}

#[test]
fn a_command_typed_while_a_shell_starts_slowly_waits_for_the_command_line() {
    let tester = PaneTester::start(Plan {
        prepare_home: |home| fs::write(home.join(".zshrc"), "echo loading\nsleep 0.8\n").unwrap(),
        ..Plan::for_shell(ShellId::Zsh)
    });
    tester.wait_for_output("loading");
    tester.enter("echo typed early");
    tester.wait_for_output("loading\n~\n❯ echo typed early\ntyped early\n");
}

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
