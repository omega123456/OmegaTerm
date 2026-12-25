use std::fs;
use std::path::{Component, Path, PathBuf};

const REPOSITORY_NAME: &str = ".git";
const OTHER_PLACE_START: &str = "gitdir:";
const HEAD_FILE: &str = "HEAD";
const MAIN_REPOSITORY_FILE: &str = "commondir";
const BRANCH_START: &str = "ref: refs/heads/";
const REFERENCE_START: &str = "ref: ";
const SHORT_COMMIT_LENGTH: usize = 7;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CheckedOut {
    Branch(String),
    Commit(String),
}

impl CheckedOut {
    fn in_head(head: &str) -> Option<Self> {
        let branch = head
            .strip_prefix(BRANCH_START)
            .or_else(|| head.strip_prefix(REFERENCE_START));
        if let Some(branch) = branch {
            return Some(Self::Branch(branch.into()));
        }
        head.get(..SHORT_COMMIT_LENGTH)
            .map(|commit| Self::Commit(commit.into()))
    }

    pub fn branch(&self) -> Option<&str> {
        match self {
            Self::Branch(branch) => Some(branch),
            Self::Commit(_) => None,
        }
    }

    pub fn text(&self) -> &str {
        match self {
            Self::Branch(text) | Self::Commit(text) => text,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorkingCopy {
    pub folder: PathBuf,
    pub checked_out: Option<CheckedOut>,
    pub main_repository: Option<PathBuf>,
}

impl WorkingCopy {
    pub fn around(folder: &Path) -> Option<Self> {
        folder.ancestors().find_map(Self::at)
    }

    fn at(folder: &Path) -> Option<Self> {
        let repository = repository_in(folder)?;
        let head = fs::read_to_string(repository.join(HEAD_FILE)).ok()?;
        Some(Self {
            folder: folder.into(),
            checked_out: CheckedOut::in_head(head.trim()),
            main_repository: main_repository_of(&repository),
        })
    }

    pub fn main_folder(&self) -> PathBuf {
        let Some(repository) = &self.main_repository else {
            return self.folder.clone();
        };
        let is_beside_its_files = repository.ends_with(REPOSITORY_NAME);
        repository
            .parent()
            .filter(|_| is_beside_its_files)
            .unwrap_or(repository)
            .into()
    }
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

fn main_repository_of(repository: &Path) -> Option<PathBuf> {
    let place = fs::read_to_string(repository.join(MAIN_REPOSITORY_FILE)).ok()?;
    Some(without_steps_back(&repository.join(place.trim())))
}

fn without_steps_back(path: &Path) -> PathBuf {
    let mut direct = PathBuf::new();
    for part in path.components() {
        if part == Component::ParentDir {
            direct.pop();
            continue;
        }
        direct.push(part);
    }
    direct
}
