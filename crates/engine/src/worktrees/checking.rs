use std::path::Path;

use super::listing::worktrees_of;
use super::overview::short_commit;
use super::reading::{read, read_here};
use crate::contract::shells::Platform;
use crate::contract::worktrees::{
    ChangedFile, CheckedWorktree, WorktreeContents, WorktreeEntry, WorktreeState,
};
use crate::git::GitProblem;
use crate::repository_settings::names_a_program;

const CHANGED_FILES: [&str; 8] = [
    "-c",
    "safe.bareRepository=explicit",
    "status",
    "--porcelain",
    "-z",
    "--no-renames",
    "--untracked-files=all",
    "--ignore-submodules=none",
];
const FILE_END: char = '\0';
const STATE_LENGTH: usize = 3;
const NEW_FILE_STATES: [&str; 2] = ["??", "A"];
const COMMIT_IN_USE: [&str; 4] = ["rev-parse", "--verify", "--quiet", "HEAD^{commit}"];
const USUAL_REMOTE_BRANCH: &str = "refs/remotes/origin/HEAD";
const FOLDER_OF_SUBMODULES: [&str; 3] = ["rev-parse", "--git-path", "modules"];

pub struct WorktreeQuestion<'question> {
    pub main_folder: &'question Path,
    pub worktree: &'question WorktreeEntry,
}

impl WorktreeQuestion<'_> {
    pub fn answer(&self) -> CheckedWorktree {
        let worktrees = worktrees_to_check(self.main_folder).unwrap_or_default();
        let is_this_one = |worktree: &&WorktreeEntry| worktree.folder == self.worktree.folder;
        let Some(worktree) = worktrees.iter().find(is_this_one) else {
            return CheckedWorktree {
                worktree: self.worktree.clone(),
                state: WorktreeState::Unknown,
            };
        };
        let main = MainWork::read(self.main_folder, worktrees.first());
        CheckedWorktree {
            worktree: worktree.clone(),
            state: main.state_of(worktree),
        }
    }
}

pub(super) fn worktrees_to_check(main_folder: &Path) -> Result<Vec<WorktreeEntry>, GitProblem> {
    if names_a_program(main_folder, Platform::current()) {
        return Err(GitProblem::Refused);
    }
    worktrees_of(main_folder)
}

pub(super) struct MainWork {
    commit: Option<MainCommit>,
}

impl MainWork {
    pub(super) fn read(folder: &Path, main: Option<&WorktreeEntry>) -> Self {
        Self {
            commit: MainCommit::read(folder, main).ok(),
        }
    }

    pub(super) fn state_of(&self, worktree: &WorktreeEntry) -> WorktreeState {
        if names_a_program(&worktree.folder, Platform::current()) {
            return WorktreeState::Unknown;
        }
        if worktree.lock.is_some() {
            return WorktreeState::Locked;
        }
        if worktree.is_folder_missing {
            return WorktreeState::FolderMissing;
        }
        let Some(main) = &self.commit else {
            return WorktreeState::Unknown;
        };
        main.contents_of(worktree)
            .map_or(WorktreeState::Unknown, WorktreeState::Checked)
    }
}

struct MainCommit {
    name: String,
    commit: String,
    has_usual_remote_branch: bool,
}

impl MainCommit {
    fn read(folder: &Path, main: Option<&WorktreeEntry>) -> Result<Self, GitProblem> {
        let commit = read(folder, &COMMIT_IN_USE)?;
        let commit = commit.trim();
        let branch = main.and_then(|main| main.branch.as_deref());
        let name = branch.unwrap_or_else(|| short_commit(commit));
        let has_usual_remote_branch = read(
            folder,
            &["rev-parse", "--verify", "--quiet", USUAL_REMOTE_BRANCH],
        )
        .is_ok();
        Ok(Self {
            name: name.into(),
            commit: commit.into(),
            has_usual_remote_branch,
        })
    }

    fn contents_of(&self, worktree: &WorktreeEntry) -> Result<WorktreeContents, GitProblem> {
        let folder = &worktree.folder;
        Ok(WorktreeContents {
            changed_files: changed_files_in(&read_here(folder, &CHANGED_FILES)?),
            commits_not_in_main: self.commits_missing_in(folder)?,
            commits_on_no_branch: commits_on_no_branch(worktree)?,
            main_name: self.name.clone(),
            has_submodules: has_submodules(folder)?,
        })
    }

    fn commits_missing_in(&self, folder: &Path) -> Result<usize, GitProblem> {
        let mut arguments = vec!["rev-list", "--count", "HEAD", "--not", &self.commit];
        if self.has_usual_remote_branch {
            arguments.push(USUAL_REMOTE_BRANCH);
        }
        count(folder, &arguments)
    }
}

pub fn changed_files_in(status: &str) -> Vec<ChangedFile> {
    let files = status.split(FILE_END);
    files
        .filter_map(|file| {
            let path = file.get(STATE_LENGTH..)?;
            let is_new = NEW_FILE_STATES.iter().any(|state| file.starts_with(state));
            Some(ChangedFile {
                path: path.into(),
                is_new,
            })
        })
        .collect()
}

fn commits_on_no_branch(worktree: &WorktreeEntry) -> Result<usize, GitProblem> {
    if worktree.branch.is_some() {
        return Ok(0);
    }
    let arguments = [
        "rev-list",
        "--count",
        "HEAD",
        "--not",
        "--branches",
        "--tags",
        "--remotes",
    ];
    count(&worktree.folder, &arguments)
}

fn count(folder: &Path, arguments: &[&str]) -> Result<usize, GitProblem> {
    let number = read(folder, arguments)?;
    number.trim().parse().map_err(|_| GitProblem::NoAnswer)
}

fn has_submodules(folder: &Path) -> Result<bool, GitProblem> {
    let place = read(folder, &FOLDER_OF_SUBMODULES)?;
    Ok(folder.join(place.trim()).is_dir())
}
