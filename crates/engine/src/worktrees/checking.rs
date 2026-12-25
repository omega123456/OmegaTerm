use std::path::Path;

use super::listing::worktrees_of;
use super::overview::short_commit;
use super::reading::read;
use crate::contract::worktrees::{
    ChangedFile, CheckedWorktree, WorktreeContents, WorktreeEntry, WorktreeState,
};
use crate::git::GitProblem;

const CHANGED_FILES: [&str; 6] = [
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
        let worktrees = worktrees_of(self.main_folder).unwrap_or_default();
        let is_this_one = |worktree: &&WorktreeEntry| worktree.folder == self.worktree.folder;
        let Some(worktree) = worktrees.iter().find(is_this_one) else {
            return CheckedWorktree {
                worktree: self.worktree.clone(),
                state: WorktreeState::Unknown,
            };
        };
        let main_branch = worktrees.first().and_then(|main| main.branch.clone());
        CheckedWorktree {
            worktree: worktree.clone(),
            state: self
                .state_of(worktree, main_branch)
                .unwrap_or(WorktreeState::Unknown),
        }
    }

    fn state_of(
        &self,
        worktree: &WorktreeEntry,
        main_branch: Option<String>,
    ) -> Result<WorktreeState, GitProblem> {
        if worktree.lock.is_some() {
            return Ok(WorktreeState::Locked);
        }
        if worktree.is_folder_missing {
            return Ok(WorktreeState::FolderMissing);
        }
        self.contents_of(worktree, main_branch)
            .map(WorktreeState::Checked)
    }

    fn contents_of(
        &self,
        worktree: &WorktreeEntry,
        main_branch: Option<String>,
    ) -> Result<WorktreeContents, GitProblem> {
        let folder = &worktree.folder;
        let main_commit = read(self.main_folder, &COMMIT_IN_USE)?;
        let main_commit = main_commit.trim();
        Ok(WorktreeContents {
            changed_files: changed_files_in(&read(folder, &CHANGED_FILES)?),
            commits_not_in_main: commits_missing_in(main_commit, folder)?,
            commits_on_no_branch: commits_on_no_branch(worktree)?,
            main_name: main_branch.unwrap_or_else(|| short_commit(main_commit).into()),
            has_submodules: has_submodules(folder)?,
        })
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

fn commits_missing_in(main_commit: &str, folder: &Path) -> Result<usize, GitProblem> {
    let mut arguments = vec!["rev-list", "--count", "HEAD", "--not", main_commit];
    let has_usual_remote_branch = read(
        folder,
        &["rev-parse", "--verify", "--quiet", USUAL_REMOTE_BRANCH],
    );
    if has_usual_remote_branch.is_ok() {
        arguments.push(USUAL_REMOTE_BRANCH);
    }
    count(folder, &arguments)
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
