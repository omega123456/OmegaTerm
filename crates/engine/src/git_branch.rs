use std::fs;
use std::path::{Path, PathBuf};

const REPOSITORY_NAME: &str = ".git";
const OTHER_PLACE_START: &str = "gitdir:";
const HEAD_FILE: &str = "HEAD";
const BRANCH_START: &str = "ref: refs/heads/";
const REFERENCE_START: &str = "ref: ";
const SHORT_COMMIT_LENGTH: usize = 7;

pub fn branch_of(folder: &Path) -> Option<String> {
    let repository = folder.ancestors().find_map(repository_in)?;
    let head = fs::read_to_string(repository.join(HEAD_FILE)).ok()?;
    branch_in_head(head.trim())
}

fn repository_in(folder: &Path) -> Option<PathBuf> {
    let place = folder.join(REPOSITORY_NAME);
    if place.is_dir() {
        return Some(place);
    }
    let text = fs::read_to_string(&place).ok()?;
    let other_place = text.trim().strip_prefix(OTHER_PLACE_START)?.trim();
    Some(folder.join(other_place))
}

fn branch_in_head(head: &str) -> Option<String> {
    let branch = head
        .strip_prefix(BRANCH_START)
        .or_else(|| head.strip_prefix(REFERENCE_START));
    if let Some(branch) = branch {
        return Some(branch.into());
    }
    head.get(..SHORT_COMMIT_LENGTH).map(Into::into)
}
