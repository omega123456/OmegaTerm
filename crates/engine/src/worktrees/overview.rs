use std::path::Path;
use std::time::Duration;

use super::folder::{WorktreePlaces, names_in};
use super::listing::worktrees_of;
use super::names::suggested_name;
use super::reading::read;
use crate::contract::worktrees::{
    RepositoryPlace, StartingPoint, WorktreeEntry, WorktreeFolder, WorktreeOverview,
    WorktreeProblem,
};
use crate::git::{GitCall, GitProblem};

const LIST_OF_BRANCHES: [&str; 4] = [
    "for-each-ref",
    "--format=%(refname)",
    "refs/heads",
    "refs/remotes",
];
const LOCAL_START: &str = "refs/heads/";
const REMOTE_START: &str = "refs/remotes/";
const REMOTE_NAME_END: char = '/';
const NAME_OF_THE_USUAL_BRANCH: &str = "HEAD";
const COMMIT_IN_USE: [&str; 4] = ["rev-parse", "--verify", "--quiet", "HEAD^{commit}"];
const SHORT_COMMIT_LENGTH: usize = 7;
const CHANGED_FILES: [&str; 4] = [
    "status",
    "--porcelain",
    "--no-renames",
    "--untracked-files=all",
];
const PATIENCE_FOR_CHANGED_FILES: Duration = Duration::from_secs(1);

pub struct OverviewQuestion<'question> {
    pub place: &'question RepositoryPlace,
    pub setting: &'question WorktreeFolder,
    pub home: &'question Path,
}

impl OverviewQuestion<'_> {
    pub fn answer(&self) -> Result<WorktreeOverview, WorktreeProblem> {
        let folder = &self.place.folder;
        let worktrees = worktrees_of(folder)?;
        let branches = read(folder, &LIST_OF_BRANCHES)?;
        let local_branches = names_after(LOCAL_START, &branches);
        let remote_branches = remote_branches_in(&branches);
        let new_folders_in = WorktreePlaces {
            setting: self.setting,
            main_folder: &self.place.main_folder,
            home: self.home,
        }
        .folder();
        let taken_folder_names = names_in(&new_folders_in);
        let taken = [
            local_branches.as_slice(),
            remote_branches.as_slice(),
            taken_folder_names.as_slice(),
        ]
        .concat();
        Ok(WorktreeOverview {
            place: self.place.clone(),
            start: self.starting_point(&worktrees)?,
            suggested_name: suggested_name(&taken),
            worktrees,
            local_branches,
            remote_branches,
            new_folders_in,
            taken_folder_names,
        })
    }

    fn starting_point(
        &self,
        worktrees: &[WorktreeEntry],
    ) -> Result<StartingPoint, WorktreeProblem> {
        let folder = &self.place.folder;
        let commit = read(folder, &COMMIT_IN_USE).map_err(|problem| match problem {
            GitProblem::Refused => WorktreeProblem::NoCommits,
            _ => problem.into(),
        })?;
        let commit = commit.trim();
        let branch = worktrees
            .iter()
            .find(|worktree| worktree.folder == *folder)
            .and_then(|worktree| worktree.branch.clone());
        Ok(StartingPoint {
            name: branch.unwrap_or_else(|| short_commit(commit).into()),
            commit: commit.into(),
            changed_files: changed_files_in(folder),
        })
    }
}

pub fn short_commit(commit: &str) -> &str {
    commit.get(..SHORT_COMMIT_LENGTH).unwrap_or(commit)
}

fn changed_files_in(folder: &Path) -> Option<usize> {
    let call = GitCall {
        folder,
        arguments: &CHANGED_FILES,
        patience: PATIENCE_FOR_CHANGED_FILES,
    };
    call.output().map(|files| files.lines().count())
}

fn names_after(start: &str, branches: &str) -> Vec<String> {
    branches
        .lines()
        .filter_map(|branch| branch.strip_prefix(start))
        .map(Into::into)
        .collect()
}

fn remote_branches_in(branches: &str) -> Vec<String> {
    names_after(REMOTE_START, branches)
        .iter()
        .filter_map(|branch| branch.split_once(REMOTE_NAME_END))
        .map(|(_, name)| name.to_owned())
        .filter(|name| name != NAME_OF_THE_USUAL_BRANCH)
        .collect()
}
