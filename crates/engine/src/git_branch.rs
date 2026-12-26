use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::contract::shells::Platform;
use crate::network_paths::UntrustedPath;

pub const REPOSITORY_NAME: &str = ".git";
const OTHER_PLACE_START: &str = "gitdir:";
const HEAD_FILE: &str = "HEAD";
pub const MAIN_REPOSITORY_FILE: &str = "commondir";
const BRANCH_START: &str = "ref: refs/heads/";
const REFERENCE_START: &str = "ref: ";
const SHORT_COMMIT_LENGTH: usize = 7;
const LINE_ENDS: [char; 2] = ['\r', '\n'];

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
    pub repository: PathBuf,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RepositoryAround {
    Nowhere,
    Found(WorkingCopy),
    Refused(PathBuf),
}

impl RepositoryAround {
    pub fn of(folder: &Path, platform: Platform) -> Self {
        folder
            .ancestors()
            .map(|folder| Self::in_folder(folder, platform))
            .find(|around| *around != Self::Nowhere)
            .unwrap_or(Self::Nowhere)
    }

    fn in_folder(folder: &Path, platform: Platform) -> Self {
        match WorkingCopy::at(folder, platform) {
            Ok(Some(copy)) => Self::Found(copy),
            Ok(None) => Self::Nowhere,
            Err(LeadsToAnotherComputer) => Self::Refused(folder.into()),
        }
    }
}

struct LeadsToAnotherComputer;

pub fn may_run_git_in(folder: &Path, platform: Platform) -> bool {
    !folder
        .ancestors()
        .any(|ancestor| leads_to_another_computer(ancestor, platform))
}

fn leads_to_another_computer(folder: &Path, platform: Platform) -> bool {
    let is_a_refused_working_copy = WorkingCopy::at(folder, platform).is_err();
    let is_a_refused_repository = main_repository_of(folder, platform).is_err();
    is_a_refused_working_copy || is_a_refused_repository
}

impl WorkingCopy {
    fn at(folder: &Path, platform: Platform) -> Result<Option<Self>, LeadsToAnotherComputer> {
        let Some(repository) = repository_in(folder, platform)? else {
            return Ok(None);
        };
        let main_repository = main_repository_of(&repository, platform)?;
        let Some(head) = text_of(&repository.join(HEAD_FILE)) else {
            return Ok(None);
        };
        Ok(Some(Self {
            folder: folder.into(),
            checked_out: CheckedOut::in_head(head.trim()),
            main_repository,
            repository,
        }))
    }

    pub fn shared_repository(&self) -> &Path {
        self.main_repository.as_deref().unwrap_or(&self.repository)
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

fn repository_in(
    folder: &Path,
    platform: Platform,
) -> Result<Option<PathBuf>, LeadsToAnotherComputer> {
    let place = folder.join(REPOSITORY_NAME);
    if place.is_dir() {
        return Ok(Some(place));
    }
    let Some(text) = text_of(&place) else {
        return Ok(None);
    };
    let Some(other_place) = text.strip_prefix(OTHER_PLACE_START) else {
        return Ok(None);
    };
    let other_place = other_place.strip_prefix(' ').unwrap_or(other_place);
    followed(without_line_ends(other_place), folder, platform).map(Some)
}

fn main_repository_of(
    repository: &Path,
    platform: Platform,
) -> Result<Option<PathBuf>, LeadsToAnotherComputer> {
    let main_repository = written_main_repository_of(repository, platform)?;
    Ok(main_repository.as_deref().map(without_steps_back))
}

pub fn shared_files_of(repository: &Path, platform: Platform) -> Option<PathBuf> {
    let main_repository = written_main_repository_of(repository, platform).ok()?;
    Some(main_repository.unwrap_or_else(|| repository.into()))
}

fn written_main_repository_of(
    repository: &Path,
    platform: Platform,
) -> Result<Option<PathBuf>, LeadsToAnotherComputer> {
    let Some(text) = text_of(&repository.join(MAIN_REPOSITORY_FILE)) else {
        return Ok(None);
    };
    followed(without_line_ends(&text), repository, platform).map(Some)
}

fn without_line_ends(text: &str) -> &str {
    text.trim_end_matches(LINE_ENDS)
}

pub fn text_of(file: &Path) -> Option<String> {
    let bytes = fs::read(file).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn followed(
    written_path: &str,
    current_folder: &Path,
    platform: Platform,
) -> Result<PathBuf, LeadsToAnotherComputer> {
    let untrusted_path = UntrustedPath {
        path: Path::new(written_path.trim()),
        current_folder: Some(current_folder),
    };
    if !untrusted_path.may_be_looked_up(platform) {
        return Err(LeadsToAnotherComputer);
    }
    Ok(current_folder.join(written_path))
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
