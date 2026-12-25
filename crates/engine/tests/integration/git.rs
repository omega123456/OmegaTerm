use std::path::Path;
use std::process::Command;
use std::time::Duration;

use omegaterm_engine::git::{GitCall, GitProblem};

const LONG: Duration = Duration::from_secs(5);

fn call(patience: Duration) -> GitCall<'static> {
    GitCall {
        folder: Path::new("."),
        arguments: &["--version"],
        patience,
    }
}

#[test]
fn the_output_of_git_is_returned() {
    assert!(call(LONG).output().unwrap().starts_with("git version"));
}

#[test]
fn a_missing_git_gives_nothing() {
    let missing = Command::new("omegaterm-has-no-such-program");
    assert_eq!(call(LONG).answer_of(missing), Err(GitProblem::Missing));
}

#[test]
fn a_failure_of_git_gives_nothing() {
    let refused = GitCall {
        arguments: &["no-such-command"],
        ..call(LONG)
    };
    assert_eq!(refused.answer(), Err(GitProblem::Refused));
    assert_eq!(refused.output(), None);
}

#[cfg(unix)]
#[test]
fn a_slow_git_is_stopped() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;
    use std::time::Instant;

    use tempfile::TempDir;

    let files = TempDir::new().unwrap();
    let slow_git = files.path().join("slow-git");
    fs::write(&slow_git, "#!/bin/sh\nexec /bin/sleep 60\n").unwrap();
    fs::set_permissions(&slow_git, fs::Permissions::from_mode(0o700)).unwrap();

    let started = Instant::now();
    let answer = call(Duration::from_millis(20)).answer_of(Command::new(slow_git));
    assert_eq!(answer, Err(GitProblem::NoAnswer));
    assert!(started.elapsed() < LONG);
}
