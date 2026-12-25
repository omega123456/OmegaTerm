use std::path::{Path, PathBuf};

use super::folder::real_folder;
use super::reading::read;
use crate::contract::worktrees::{WorktreeEntry, WorktreeLock};
use crate::git::GitProblem;

const LIST: [&str; 3] = ["worktree", "list", "--porcelain"];
const FOLDER: &str = "worktree ";
const BRANCH: &str = "branch refs/heads/";
const LOCK: &str = "locked";
const REASON_WHILE_BEING_MADE: &str = "initializing";

pub fn worktrees_of(repository: &Path) -> Result<Vec<WorktreeEntry>, GitProblem> {
    read(repository, &LIST).map(|list| entries_in(&list))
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
