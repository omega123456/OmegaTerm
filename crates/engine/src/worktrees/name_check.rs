use std::path::PathBuf;

use super::folder::{folder_name_of, free_name, is_name_of_a_device, is_same_name};
use crate::contract::shells::Platform;
use crate::contract::worktrees::{WorktreeEntry, WorktreeOverview};

const PART_SEPARATOR: char = '/';
const OPTION_START: char = '-';
const WHOLE_NAMES_GIT_REFUSES: [&str; 2] = ["HEAD", "@"];
const TEXTS_GIT_REFUSES: [&str; 2] = ["..", "@{"];
const CHARACTERS_GIT_REFUSES: [char; 8] = [' ', '~', '^', ':', '?', '*', '[', '\\'];
const HIDDEN_START: char = '.';
const LOCK_FILE_ENDING: &str = ".lock";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NewFolder {
    pub folder: PathBuf,
    pub is_beside_a_taken_one: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NameCheck {
    Empty,
    Invalid,
    NewBranch(NewFolder),
    ExistingBranch(NewFolder),
    ExistingWorktree(WorktreeEntry),
    MainCheckout,
    OnlyOnARemote,
    DiffersInCapitals(String),
    BesideABranch(String),
}

impl NameCheck {
    pub fn of(name: &str, overview: &WorktreeOverview) -> Self {
        let name = name.trim();
        if name.is_empty() {
            return Self::Empty;
        }
        if !is_branch_name(name) {
            return Self::Invalid;
        }
        if let Some(worktree) = overview.worktree_called(name) {
            return Self::of_worktree(worktree);
        }
        if overview.local_branches.iter().any(|branch| branch == name) {
            return Self::ExistingBranch(overview.new_folder_for(name));
        }
        if let Some(branch) = overview.branch_that_differs_in_capitals(name) {
            return Self::DiffersInCapitals(branch.into());
        }
        if overview.remote_branches.iter().any(|branch| branch == name) {
            return Self::OnlyOnARemote;
        }
        if let Some(branch) = overview.branch_in_the_way_of(name) {
            return Self::BesideABranch(branch.into());
        }
        Self::NewBranch(overview.new_folder_for(name))
    }

    fn of_worktree(worktree: &WorktreeEntry) -> Self {
        if worktree.is_main {
            return Self::MainCheckout;
        }
        Self::ExistingWorktree(worktree.clone())
    }
}

impl WorktreeOverview {
    fn worktree_called(&self, name: &str) -> Option<&WorktreeEntry> {
        let has_branch = |worktree: &&WorktreeEntry| worktree.branch.as_deref() == Some(name);
        let has_free_shown_name = !self.local_branches.iter().any(|branch| branch == name);
        let is_shown_as = |worktree: &&WorktreeEntry| {
            let matches = match worktree.branch.as_deref() {
                Some(branch) => crate::contract::worktrees::name_matches_branch(name, branch),
                None => worktree.shown_name() == name,
            };
            has_free_shown_name && !worktree.is_main && matches
        };
        let worktrees = || self.worktrees.iter();
        worktrees()
            .find(has_branch)
            .or_else(|| worktrees().find(is_shown_as))
    }

    fn branch_that_differs_in_capitals(&self, name: &str) -> Option<&String> {
        self.local_branches
            .iter()
            .find(|branch| is_same_name(branch, name))
    }

    fn branch_in_the_way_of(&self, name: &str) -> Option<&String> {
        self.local_branches
            .iter()
            .find(|branch| is_inside(name, branch) || is_inside(branch, name))
    }

    fn new_folder_for(&self, branch: &str) -> NewFolder {
        let wanted = folder_name_of(branch);
        let name = free_name(wanted.clone(), &self.taken_folder_names);
        NewFolder {
            folder: self.new_folders_in.join(&name),
            is_beside_a_taken_one: name != wanted,
        }
    }
}

fn is_inside(name: &str, outer: &str) -> bool {
    let name = name.to_lowercase();
    let rest = name.strip_prefix(&outer.to_lowercase());
    rest.is_some_and(|rest| rest.starts_with(PART_SEPARATOR))
}

fn is_branch_name(name: &str) -> bool {
    let has_refused_character =
        name.contains(CHARACTERS_GIT_REFUSES) || name.contains(char::is_control);
    let has_refused_text = TEXTS_GIT_REFUSES.iter().any(|text| name.contains(text));
    let is_refused = has_refused_character
        || has_refused_text
        || name.starts_with(OPTION_START)
        || WHOLE_NAMES_GIT_REFUSES.contains(&name);
    !is_refused && name.split(PART_SEPARATOR).all(is_part_of_a_branch_name)
}

fn is_part_of_a_branch_name(part: &str) -> bool {
    let is_refused_everywhere = part.is_empty()
        || part.starts_with(HIDDEN_START)
        || part.ends_with(HIDDEN_START)
        || part.ends_with(LOCK_FILE_ENDING);
    let is_refused_here = Platform::current() == Platform::Windows && is_name_of_a_device(part);
    !is_refused_everywhere && !is_refused_here
}
