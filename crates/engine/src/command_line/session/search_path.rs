use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use crossbeam_channel::Receiver;

use super::PaneSession;
use super::levels::ShellLevel;
use crate::background_programs::BackgroundQuestion;
use crate::contract::shells::ShellId;

const QUESTION_FOR_FISH: [&str; 2] = ["-c", "string join : -- $PATH"];

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SearchPath {
    Known(OsString),
    AskFish { program: PathBuf, home: PathBuf },
    SameAsThisApp,
}

impl SearchPath {
    pub fn find(self, patience: Duration, stop: &Receiver<()>) -> Option<OsString> {
        match self {
            Self::Known(folders) => Some(folders),
            Self::AskFish { program, home } => answer_of_fish(BackgroundQuestion {
                program: question_for_fish(&program, &home),
                patience,
                stop,
            }),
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
            return SearchPath::AskFish {
                program: self.setup.shell.program.clone(),
                home: self.setup.places.home.clone(),
            };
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

fn question_for_fish(program: &Path, home: &Path) -> Command {
    let mut question = Command::new(program);
    question.args(QUESTION_FOR_FISH).env("HOME", home);
    question
}

fn answer_of_fish(question: BackgroundQuestion<'_>) -> Option<OsString> {
    let answer = question.answer().inspect_err(warn_unless_stopped).ok()?;
    let folders = answer.trim_end();
    let is_readable = !folders.contains(char::REPLACEMENT_CHARACTER);
    let is_told = !folders.is_empty() && is_readable;
    is_told.then(|| folders.into())
}

fn warn_unless_stopped(error: &io::Error) {
    if error.kind() != io::ErrorKind::Interrupted {
        log::warn!("fish did not tell its search path: {error}");
    }
}
