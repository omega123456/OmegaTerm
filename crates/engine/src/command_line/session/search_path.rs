use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use super::PaneSession;
use super::levels::ShellLevel;
use crate::contract::shells::ShellId;

const QUESTION_FOR_FISH: [&str; 2] = ["-c", "string join : -- $PATH"];

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SearchPath {
    Known(OsString),
    AskFish(PathBuf),
    SameAsThisApp,
}

impl SearchPath {
    pub fn find(self) -> Option<OsString> {
        match self {
            Self::Known(folders) => Some(folders),
            Self::AskFish(program) => answer_of_fish(program),
            Self::SameAsThisApp => None,
        }
    }
}

impl PaneSession {
    pub(super) fn search_path(&self) -> SearchPath {
        let known = self.levels.current().known_search_path();
        if let Some(folders) = known {
            return SearchPath::Known(folders);
        }
        if self.setup.shell.id == ShellId::Fish {
            return SearchPath::AskFish(self.setup.shell.program.clone());
        }
        SearchPath::SameAsThisApp
    }
}

impl ShellLevel {
    #[cfg(windows)]
    fn known_search_path(&self) -> Option<OsString> {
        let folders = self.windows_names.reported_program_folders()?;
        std::env::join_paths(folders).ok()
    }

    #[cfg(unix)]
    fn known_search_path(&self) -> Option<OsString> {
        const SEARCH_PATH: &str = "PATH";
        let folders = self.fish.as_ref()?.known_variable(SEARCH_PATH)?;
        Some(folders.into())
    }
}

fn answer_of_fish(program: PathBuf) -> Option<OsString> {
    let answer = Command::new(program)
        .args(QUESTION_FOR_FISH)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let folders = String::from_utf8(answer.stdout).ok()?;
    let folders = folders.trim_end();
    (!folders.is_empty()).then(|| folders.into())
}
