use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::identifiers::PaneId;

const DEFAULT_WORKTREE_FOLDER: &str = "~/.worktrees/$project";
const VARIABLE_MARK: char = '$';
const REPOSITORY_FILES: &str = ".git";
const PREFIX_OF_CLAUDE_CODE: &str = "worktree-";

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(into = "String", try_from = "String")]
pub struct WorktreeFolder(String);

#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[error("this can't be a folder for worktrees")]
pub struct UnusableWorktreeFolder;

impl WorktreeFolder {
    pub const HOME: &str = "~";
    pub const PROJECT: &str = "$project";

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for WorktreeFolder {
    fn default() -> Self {
        Self(DEFAULT_WORKTREE_FOLDER.into())
    }
}

impl TryFrom<String> for WorktreeFolder {
    type Error = UnusableWorktreeFolder;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let is_usable = is_readable(&text) && has_known_variables(&text) && leads_somewhere(&text);
        is_usable
            .then_some(Self(text))
            .ok_or(UnusableWorktreeFolder)
    }
}

impl From<WorktreeFolder> for String {
    fn from(folder: WorktreeFolder) -> Self {
        folder.0
    }
}

impl fmt::Display for WorktreeFolder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

fn is_readable(text: &str) -> bool {
    let is_trimmed = text.trim() == text;
    is_trimmed && !text.is_empty() && !text.chars().any(char::is_control)
}

fn has_known_variables(text: &str) -> bool {
    !text
        .replace(WorktreeFolder::PROJECT, "")
        .contains(VARIABLE_MARK)
}

fn leads_somewhere(text: &str) -> bool {
    let path = Path::new(text);
    let has_steps_back = path
        .components()
        .any(|part| matches!(part, Component::ParentDir | Component::CurDir));
    if has_steps_back {
        return false;
    }
    path.is_absolute() || starts_with_a_folder_name(path)
}

fn starts_with_a_folder_name(path: &Path) -> bool {
    let Some(Component::Normal(first)) = path.components().next() else {
        return false;
    };
    let first = first.to_string_lossy();
    let is_home_of_someone =
        first.starts_with(WorktreeFolder::HOME) && first != WorktreeFolder::HOME;
    !is_home_of_someone && first != REPOSITORY_FILES
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum RefusalReason {
    LeadsToAnotherComputer,
    NamesAProgram,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct RefusedRepository {
    pub folder: PathBuf,
    pub reason: RefusalReason,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepositoryPlace {
    pub project: String,
    pub main_folder: PathBuf,
    pub folder: PathBuf,
    pub worktree: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WorktreeLock {
    BeingMade,
    ByGit,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorktreeEntry {
    pub folder: PathBuf,
    pub branch: Option<String>,
    pub is_main: bool,
    pub lock: Option<WorktreeLock>,
    pub is_folder_missing: bool,
}

impl WorktreeEntry {
    pub fn shown_name(&self) -> String {
        shown_worktree_name(self.branch.as_deref(), &self.folder)
    }
}

pub fn shown_worktree_name(branch: Option<&str>, folder: &Path) -> String {
    let folder_name = folder.file_name().unwrap_or(folder.as_os_str());
    match branch {
        Some(branch) if folder_name != branch => shown_branch_name(branch).into(),
        _ => folder_name.to_string_lossy().into_owned(),
    }
}

pub fn name_matches_branch(name: &str, branch: &str) -> bool {
    name == branch || name == shown_branch_name(branch)
}

pub fn shown_branch_name(branch: &str) -> &str {
    branch
        .strip_prefix(PREFIX_OF_CLAUDE_CODE)
        .filter(|name| !name.is_empty())
        .unwrap_or(branch)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StartingPoint {
    pub name: String,
    pub commit: String,
    pub changed_files: Option<usize>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorktreeOverview {
    pub place: RepositoryPlace,
    pub start: StartingPoint,
    pub worktrees: Vec<WorktreeEntry>,
    pub local_branches: Vec<String>,
    pub remote_branches: Vec<String>,
    pub new_folders_in: PathBuf,
    pub taken_folder_names: Vec<String>,
    pub suggested_name: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WantedWorktree {
    pub pane: PaneId,
    pub place: RepositoryPlace,
    pub name: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CreatedWorktree {
    pub folder: PathBuf,
    pub has_hook_failed: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorktreeProblem {
    GitMissing,
    DeveloperToolsMissing,
    NoAnswer,
    NoCommits,
    NameNotFree,
    FolderNotMade,
    Refused,
    Stopped,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WorktreeListRound(pub u64);

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WorktreeRequest {
    ReadOverview(RepositoryPlace),
    Create(WantedWorktree),
    StopCreating,
    ReadList(RepositoryPlace),
    Check {
        main_folder: PathBuf,
        worktree: WorktreeEntry,
    },
    Remove(WantedRemoval),
    ReadLists(Vec<RepositoryPlace>),
    StopReadingLists,
    ReadListsFor {
        round: WorktreeListRound,
        places: Vec<RepositoryPlace>,
    },
    RemoveIfAllInMain(WantedRemoval),
    RetryListFor {
        round: WorktreeListRound,
        place: RepositoryPlace,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WorktreeEvent {
    OverviewRead(Arc<WorktreeOverview>),
    OverviewNotRead {
        place: RepositoryPlace,
        problem: WorktreeProblem,
    },
    Created {
        wanted: WantedWorktree,
        worktree: CreatedWorktree,
    },
    NotCreated {
        wanted: WantedWorktree,
        problem: WorktreeProblem,
    },
    ListRead {
        place: RepositoryPlace,
        worktrees: Vec<WorktreeEntry>,
    },
    ListNotRead {
        place: RepositoryPlace,
        problem: WorktreeProblem,
    },
    Checked(CheckedWorktree),
    Removed {
        wanted: WantedRemoval,
        branch: BranchEnd,
    },
    NotRemoved {
        wanted: WantedRemoval,
        problem: RemovalProblem,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChangedFile {
    pub path: String,
    pub is_new: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct WorktreeContents {
    pub changed_files: Vec<ChangedFile>,
    pub commits_not_in_main: usize,
    pub commits_on_no_branch: usize,
    pub main_name: String,
    pub has_submodules: bool,
}

impl WorktreeContents {
    pub fn is_all_in_main(&self) -> bool {
        !self.needs_force() && self.commits_not_in_main == 0
    }

    pub fn needs_force(&self) -> bool {
        let has_changes = !self.changed_files.is_empty();
        has_changes || self.commits_on_no_branch > 0 || self.has_submodules
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WorktreeState {
    Checked(WorktreeContents),
    FolderMissing,
    Locked,
    Unknown,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CheckedWorktree {
    pub worktree: WorktreeEntry,
    pub state: WorktreeState,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WantedRemoval {
    pub main_folder: PathBuf,
    pub worktree: WorktreeEntry,
    pub panes: Vec<PaneId>,
    pub is_forced: bool,
    pub deletes_branch: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BranchEnd {
    Kept,
    Deleted,
    KeptByGit,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RemovalProblem {
    HasNewChanges(WorktreeContents),
    Locked,
    NoAnswer,
    Refused,
}
