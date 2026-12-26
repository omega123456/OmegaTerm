use std::env;
use std::ffi::{OsStr, OsString};
use std::io;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, RecvTimeoutError};

use crate::background_programs::{read_in_background, stop_with_its_programs};
use crate::contract::shells::Platform;
use crate::git_branch::may_run_git_in;
use crate::terminal::programs::StartedPrograms;
use crate::worktrees::folder::real_folder;

const GIT: &str = "git";
const SEARCH_PATH: &str = "PATH";
const ASKS_FOR_PASSWORDS: &str = "GIT_TERMINAL_PROMPT";
const NEVER: &str = "0";
const FETCHES_NOTHING_THAT_IS_MISSING: &str = "GIT_NO_LAZY_FETCH";
const YES: &str = "1";
const LOOKS_NO_HIGHER_THAN: &str = "GIT_CEILING_DIRECTORIES";
const TIME_BETWEEN_LOOKS: Duration = Duration::from_millis(20);
const READING_LEAVES_THE_REPOSITORY_ALONE: [&str; 3] =
    ["--no-optional-locks", "-c", "core.fsmonitor=false"];

static HAS_DEVELOPER_TOOLS: LazyLock<bool> = LazyLock::new(finds_developer_tools);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GitProblem {
    Missing,
    DeveloperToolsMissing,
    NoAnswer,
    Refused,
    Stopped,
}

pub struct GitCall<'call> {
    pub folder: &'call Path,
    pub arguments: &'call [&'call str],
    pub patience: Duration,
}

impl GitCall<'_> {
    pub fn output(&self) -> Option<String> {
        self.answer().ok()
    }

    pub fn answer(&self) -> Result<String, GitProblem> {
        self.answer_of(git()?)
    }

    pub fn answer_of(&self, mut program: Command) -> Result<String, GitProblem> {
        check_that_git_may_run_in(self.folder)?;
        program
            .arg("-C")
            .arg(self.folder)
            .args(READING_LEAVES_THE_REPOSITORY_ALONE)
            .args(self.arguments)
            .env(FETCHES_NOTHING_THAT_IS_MISSING, YES)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        hide_window(&mut program);
        let mut running = started(&mut program)?;
        let output = self.output_in_time(&mut running);
        if output.is_none() {
            let _ = running.kill();
        }
        let status = running.wait().map_err(|_| GitProblem::NoAnswer)?;
        let output = output.ok_or(GitProblem::NoAnswer)?;
        succeeded(status)?;
        Ok(output)
    }

    fn output_in_time(&self, running: &mut Child) -> Option<String> {
        let output = read_in_background(running).ok()?;
        output.recv_timeout(self.patience).ok()
    }
}

pub struct GitWork<'work> {
    pub folder: &'work Path,
    pub arguments: Vec<OsString>,
    pub search_path: Option<&'work OsStr>,
    pub patience: Option<Duration>,
    pub stop: &'work Receiver<()>,
}

impl GitWork<'_> {
    pub fn run(&self) -> Result<(), GitProblem> {
        self.run_with(git()?)
    }

    pub fn run_with(&self, mut program: Command) -> Result<(), GitProblem> {
        check_that_git_may_run_in(self.folder)?;
        program
            .arg("-C")
            .arg(self.folder)
            .args(&self.arguments)
            .env(ASKS_FOR_PASSWORDS, NEVER)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(search_path) = self.search_path {
            program.env(SEARCH_PATH, search_path);
        }
        hide_window(&mut program);
        let mut running = started(&mut program)?;
        let programs = StartedPrograms::of_shell(running.id()).ok();
        let ending = self.wait_for_end_of(&mut running);
        if ending.is_err() {
            stop_with_its_programs(running, programs);
        }
        ending.and_then(succeeded)
    }

    fn wait_for_end_of(&self, running: &mut Child) -> Result<ExitStatus, GitProblem> {
        let started = Instant::now();
        let mut status = status_of(running)?;
        while status.is_none() {
            self.check_for_a_reason_to_stop(started)?;
            status = status_of(running)?;
        }
        status.ok_or(GitProblem::NoAnswer)
    }

    fn check_for_a_reason_to_stop(&self, started: Instant) -> Result<(), GitProblem> {
        let is_too_slow = self
            .patience
            .is_some_and(|patience| started.elapsed() > patience);
        if is_too_slow {
            return Err(GitProblem::NoAnswer);
        }
        match self.stop.recv_timeout(TIME_BETWEEN_LOOKS) {
            Err(RecvTimeoutError::Timeout) => Ok(()),
            Ok(()) | Err(RecvTimeoutError::Disconnected) => Err(GitProblem::Stopped),
        }
    }
}

pub fn git_that_stays_in(folder: &Path) -> Option<Command> {
    let real = real_folder(folder);
    let parents = [folder.parent(), real.parent()].into_iter().flatten();
    let parents = env::join_paths(parents).ok()?;
    let mut program = git().ok()?;
    program.env(LOOKS_NO_HIGHER_THAN, parents);
    Some(program)
}

pub fn refusal_to_start_git() -> GitProblem {
    log::warn!("git was not started, because the repository leads to another computer");
    GitProblem::Refused
}

fn check_that_git_may_run_in(folder: &Path) -> Result<(), GitProblem> {
    if may_run_git_in(folder, Platform::current()) {
        return Ok(());
    }
    Err(refusal_to_start_git())
}

fn git() -> Result<Command, GitProblem> {
    if !*HAS_DEVELOPER_TOOLS {
        return Err(GitProblem::DeveloperToolsMissing);
    }
    Ok(Command::new(GIT))
}

fn started(program: &mut Command) -> Result<Child, GitProblem> {
    program.spawn().map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => GitProblem::Missing,
        _ => GitProblem::NoAnswer,
    })
}

fn status_of(running: &mut Child) -> Result<Option<ExitStatus>, GitProblem> {
    running.try_wait().map_err(|_| GitProblem::NoAnswer)
}

fn succeeded(status: ExitStatus) -> Result<(), GitProblem> {
    status.success().then_some(()).ok_or(GitProblem::Refused)
}

#[cfg(target_os = "macos")]
fn finds_developer_tools() -> bool {
    let mut question = Command::new("/usr/bin/xcode-select");
    question
        .arg("-p")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    question.status().is_ok_and(|status| status.success())
}

#[cfg(not(target_os = "macos"))]
const fn finds_developer_tools() -> bool {
    true
}

#[cfg(windows)]
fn hide_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;

    use windows::Win32::System::Threading::CREATE_NO_WINDOW;

    command.creation_flags(CREATE_NO_WINDOW.0);
}

#[cfg(unix)]
const fn hide_window(_command: &mut Command) {}
