use std::path::Path;
use std::time::Duration;

use crate::contract::shells::Platform;
use crate::git::{GitCall, git_that_stays_in};
use crate::repository_settings::names_a_program;

const LONGEST_WAIT: Duration = Duration::from_secs(5);
const STATUS: [&str; 6] = [
    "-c",
    "safe.bareRepository=explicit",
    "status",
    "--porcelain=v2",
    "--branch",
    "--ignore-submodules=dirty",
];
const HEADER_START: &str = "# ";
const COUNTS_START: &str = "# branch.ab ";
const TO_PUSH_MARK: char = '+';
const TO_PULL_MARK: char = '-';
const CHANGED: &str = "changed";
const CLEAN: &str = "clean";
const REFUSED: &str = "refused";

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GitChanges {
    pub has_changed_files: bool,
    pub to_push: u32,
    pub to_pull: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FoundChanges {
    Known(GitChanges),
    Unknown,
    Refused,
}

impl FoundChanges {
    pub fn read(repository: &Path) -> Self {
        if names_a_program(repository, Platform::current()) {
            return Self::Refused;
        }
        GitChanges::read(repository).map_or(Self::Unknown, Self::Known)
    }

    pub fn in_answer(words: &[String]) -> Self {
        if words.first().is_some_and(|word| word == REFUSED) {
            return Self::Refused;
        }
        GitChanges::in_answer(words).map_or(Self::Unknown, Self::Known)
    }

    pub const fn known(self) -> Option<GitChanges> {
        match self {
            Self::Known(changes) => Some(changes),
            Self::Unknown | Self::Refused => None,
        }
    }
}

impl GitChanges {
    pub fn read(repository: &Path) -> Option<Self> {
        let call = GitCall {
            folder: repository,
            arguments: &STATUS,
            patience: LONGEST_WAIT,
        };
        let program = git_that_stays_in(repository)?;
        let status = call.answer_of(program).ok()?;
        Some(Self::in_status(&status))
    }

    pub fn in_status(status: &str) -> Self {
        let has_changed_files = status.lines().any(|line| !line.starts_with(HEADER_START));
        let counts = status
            .lines()
            .find_map(|line| line.strip_prefix(COUNTS_START))
            .unwrap_or_default();
        Self {
            has_changed_files,
            to_push: count_after(TO_PUSH_MARK, counts),
            to_pull: count_after(TO_PULL_MARK, counts),
        }
    }

    pub fn in_answer(words: &[String]) -> Option<Self> {
        let (state, counts) = words.split_first()?;
        let has_changed_files = match state.as_str() {
            CHANGED => true,
            CLEAN => false,
            _ => return None,
        };
        let counts = counts.join(" ");
        Some(Self {
            has_changed_files,
            to_push: count_after(TO_PUSH_MARK, &counts),
            to_pull: count_after(TO_PULL_MARK, &counts),
        })
    }
}

fn count_after(mark: char, counts: &str) -> u32 {
    let mut counts = counts.split_whitespace();
    let count = counts.find_map(|count| count.strip_prefix(mark));
    count
        .and_then(|count| count.parse().ok())
        .unwrap_or_default()
}
