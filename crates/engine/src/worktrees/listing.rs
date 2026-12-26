use std::fs;
use std::path::{Path, PathBuf};

use super::folder::real_folder;
use super::reading::read;
use crate::contract::shells::Platform;
use crate::contract::worktrees::{WorktreeEntry, WorktreeLock};
use crate::git::{GitProblem, refusal_to_start_git};
use crate::git_branch::{RepositoryAround, text_of};
use crate::network_paths::UntrustedPath;

const LIST: [&str; 3] = ["worktree", "list", "--porcelain"];
const FOLDER: &str = "worktree ";
const BRANCH: &str = "branch refs/heads/";
const LOCK: &str = "locked";
const REASON_WHILE_BEING_MADE: &str = "initializing";
const RECORDS_OF_WORKTREES: &str = "worktrees";
const PLACE_OF_A_WORKTREE: &str = "gitdir";

pub fn worktrees_of(repository: &Path) -> Result<Vec<WorktreeEntry>, GitProblem> {
    worktrees_on(repository, Platform::current())
}

pub fn worktrees_on(
    repository: &Path,
    platform: Platform,
) -> Result<Vec<WorktreeEntry>, GitProblem> {
    if !may_list_worktrees(repository, platform) {
        return Err(refusal_to_start_git());
    }
    read(repository, &LIST).map(|list| entries_in(&list))
}

fn may_list_worktrees(folder: &Path, platform: Platform) -> bool {
    let is_own_list_safe = may_look_up_the_records_in(folder, platform);
    match RepositoryAround::of(folder, platform) {
        RepositoryAround::Found(copy) => {
            is_own_list_safe && may_look_up_the_records_in(copy.shared_repository(), platform)
        }
        RepositoryAround::Nowhere => is_own_list_safe,
        RepositoryAround::Refused(_) => false,
    }
}

fn may_look_up_the_records_in(repository: &Path, platform: Platform) -> bool {
    let Ok(records) = fs::read_dir(repository.join(RECORDS_OF_WORKTREES)) else {
        return true;
    };
    records
        .flatten()
        .all(|record| may_look_up_the_record(&record.path(), platform))
}

fn may_look_up_the_record(record: &Path, platform: Platform) -> bool {
    let Some(written_path) = text_of(&record.join(PLACE_OF_A_WORKTREE)) else {
        return true;
    };
    let untrusted_path = UntrustedPath {
        path: Path::new(written_path.trim()),
        current_folder: Some(record),
    };
    untrusted_path.may_be_looked_up(platform)
}

pub fn entries_in(list: &str) -> Vec<WorktreeEntry> {
    let list = list.replace("\r\n", "\n");
    let descriptions = list.split("\n\n");
    let mut entries: Vec<WorktreeEntry> = descriptions.filter_map(entry_in).collect();
    if let Some(main) = entries.first_mut() {
        main.is_main = true;
    }
    entries
}

fn entry_in(description: &str) -> Option<WorktreeEntry> {
    let value_after = |start: &str| {
        let mut lines = description.lines();
        lines.find_map(|line| line.strip_prefix(start))
    };
    let folder = real_folder(&PathBuf::from(value_after(FOLDER)?));
    Some(WorktreeEntry {
        branch: value_after(BRANCH).map(Into::into),
        is_main: false,
        lock: value_after(LOCK).map(lock_with_reason),
        is_folder_missing: !folder.is_dir(),
        folder,
    })
}

fn lock_with_reason(reason: &str) -> WorktreeLock {
    if reason.trim() == REASON_WHILE_BEING_MADE {
        return WorktreeLock::BeingMade;
    }
    WorktreeLock::ByGit
}
