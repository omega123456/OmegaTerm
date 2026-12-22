use std::time::Instant;

use omegaterm_engine::contract::activity::{ExitStatus, PaneActivity, RunningCommand};

#[test]
fn only_a_running_command_counts_as_running() {
    let running = PaneActivity::Running(RunningCommand {
        text: Some("cargo build".into()),
        started: Instant::now(),
    });

    assert!(running.is_running());
    assert!(!PaneActivity::Starting.is_running());
    assert!(!PaneActivity::WaitingForCommand.is_running());
    assert!(!PaneActivity::Ended(ExitStatus::SUCCESS).is_running());
}

#[test]
fn every_status_other_than_zero_is_a_failure() {
    assert!(ExitStatus(0).is_success());
    assert!(!ExitStatus(1).is_success());
    assert!(!ExitStatus(-1).is_success());
}
