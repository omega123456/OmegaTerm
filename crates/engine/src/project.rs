use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::contract::shells::{CommandLineKind, PaneLaunch, ShellId};
use crate::git_branch::WorkingCopy;
use crate::terminal::messages::Message;

pub const HOME_MARK: &str = "~";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ReportedWorkingCopy {
    pub repository: Option<PathBuf>,
    pub branch: Option<String>,
}

impl ReportedWorkingCopy {
    pub fn read(message: &Message) -> Self {
        let mut values = message.values().into_iter();
        let mut next_value = || values.next().filter(|value| !value.is_empty());
        Self {
            repository: next_value().map(Into::into),
            branch: next_value(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct PlaceElsewhere<'level> {
    pub folder: &'level Path,
    pub home: &'level Path,
    pub working_copy: ReportedWorkingCopy,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ProjectFacts {
    pub project: Option<String>,
    pub branch: Option<String>,
    repository: Option<PathBuf>,
}

impl ProjectFacts {
    pub fn read(folder: &Path, home: &Path) -> Self {
        let Some(copy) = WorkingCopy::around(folder) else {
            return Self::without_reading(folder, home);
        };
        Self {
            project: project_name(&copy.folder, home),
            branch: copy.branch,
            repository: Some(copy.folder),
        }
    }

    pub const fn repository(&self) -> Option<&PathBuf> {
        self.repository.as_ref()
    }

    pub fn expected_in(&self, folder: &Path, home: &Path) -> Self {
        let is_same_repository = self
            .repository
            .as_ref()
            .is_some_and(|repository| folder.starts_with(repository));
        if is_same_repository {
            return self.clone();
        }
        Self::without_reading(folder, home)
    }

    pub fn without_reading(folder: &Path, home: &Path) -> Self {
        Self {
            project: project_name(folder, home),
            ..Self::default()
        }
    }

    pub fn elsewhere(place: &PlaceElsewhere<'_>) -> Self {
        let working_copy = &place.working_copy;
        let project = working_copy.repository.as_deref().unwrap_or(place.folder);
        Self {
            project: project_name(project, place.home),
            branch: working_copy.branch.clone(),
            repository: working_copy.repository.clone(),
        }
    }

    pub fn expected_at_start(launch: &PaneLaunch, home: &Path) -> Self {
        if !knows_its_folder_at_start(&launch.shell) {
            return Self::default();
        }
        Self::without_reading(&launch.folder, home)
    }
}

pub const fn knows_its_folder_at_start(shell: &ShellId) -> bool {
    let is_in_linux = matches!(shell, ShellId::Wsl(_));
    let is_plain = matches!(shell.command_line(), CommandLineKind::Plain);
    !is_in_linux && !is_plain
}

fn project_name(folder: &Path, home: &Path) -> Option<String> {
    if folder == home {
        return Some(HOME_MARK.into());
    }
    let name = folder.file_name().unwrap_or(folder.as_os_str());
    Some(readable(name)).filter(|name| !name.is_empty())
}

pub fn readable(name: &OsStr) -> String {
    name.to_string_lossy()
        .chars()
        .filter(|character| !character.is_control())
        .collect()
}
