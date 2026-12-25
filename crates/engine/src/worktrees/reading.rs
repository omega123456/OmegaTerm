use std::path::Path;
use std::time::Duration;

use crate::contract::worktrees::WorktreeProblem;
use crate::git::{GitCall, GitProblem};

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
    let call = GitCall {
        folder,
        arguments,
        patience: USUAL_PATIENCE,
    };
    call.answer()
}
