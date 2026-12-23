use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::contract::shells::{CommandLineKind, PaneLaunch, ShellId};
use crate::git_branch::WorkingCopy;

pub const HOME_MARK: &str = "~";
const LINUX_ROOT: &str = "/";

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

    pub fn in_linux(folder: &Path) -> Self {
        let name = folder.file_name().unwrap_or(OsStr::new(LINUX_ROOT));
        Self {
            project: Some(readable(name)),
            ..Self::default()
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
    !matches!(shell.command_line(), CommandLineKind::Plain)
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
