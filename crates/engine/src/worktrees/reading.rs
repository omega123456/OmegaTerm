use std::path::Path;
use std::time::Duration;

use crate::contract::worktrees::WorktreeProblem;
use crate::git::{GitCall, GitProblem, git_that_stays_in};

pub const USUAL_PATIENCE: Duration = Duration::from_secs(5);

impl From<GitProblem> for WorktreeProblem {
    fn from(problem: GitProblem) -> Self {
        match problem {
            GitProblem::Missing => Self::GitMissing,
            GitProblem::DeveloperToolsMissing => Self::DeveloperToolsMissing,
            GitProblem::NoAnswer => Self::NoAnswer,
            GitProblem::Refused => Self::Refused,
            GitProblem::Stopped => Self::Stopped,
        }
    }
}

pub fn read(folder: &Path, arguments: &[&str]) -> Result<String, GitProblem> {
    call(folder, arguments).answer()
}

pub fn read_here(folder: &Path, arguments: &[&str]) -> Result<String, GitProblem> {
    let program = git_that_stays_in(folder).ok_or(GitProblem::NoAnswer)?;
    call(folder, arguments).answer_of(program)
}

fn call<'read>(folder: &'read Path, arguments: &'read [&'read str]) -> GitCall<'read> {
    GitCall {
        folder,
        arguments,
        patience: USUAL_PATIENCE,
    }
}
