use std::io;
use std::path::PathBuf;

use crossbeam_channel::RecvError;

use super::PaneSession;
use super::background_reading::{BackgroundReader, Numbered};
use super::levels::{LevelNumber, ShellLevel};
use crate::git_changes::GitChanges;

const THREAD_NAME: &str = "git changes";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepositoryChanges {
    pub repository: PathBuf,
    pub changes: GitChanges,
}

pub struct ChangesQuestion {
    level: LevelNumber,
    repository: PathBuf,
}

#[derive(Debug)]
pub struct ReadChanges {
    level: LevelNumber,
    repository: PathBuf,
    changes: Option<GitChanges>,
}

pub type ChangeReader = BackgroundReader<ChangesQuestion, ReadChanges>;

pub fn start_change_reader() -> io::Result<ChangeReader> {
    BackgroundReader::start(THREAD_NAME, |question: ChangesQuestion| ReadChanges {
        level: question.level,
        changes: GitChanges::read(&question.repository),
        repository: question.repository,
    })
}

impl ShellLevel {
    pub fn changes_here(&self) -> Option<GitChanges> {
        let known = self.facts.changes.as_ref()?;
        let is_of_this_repository = self.facts.place.repository() == Some(&known.repository);
        is_of_this_repository.then_some(known.changes)
    }

    pub fn know_changes(&mut self, repository: PathBuf, changes: Option<GitChanges>) {
        self.facts.changes = changes.map(|changes| RepositoryChanges {
            repository,
            changes,
        });
    }
}

impl PaneSession {
    pub(super) fn ask_for_changes(&mut self) {
        let shows_changes = self.setup.options.shows_git_changes();
        let level = self.levels.current_mut();
        let is_wanted = shows_changes && level.is_fish_waiting();
        let repository = level.facts.place.repository().cloned();
        let Some(repository) = repository.filter(|_| is_wanted) else {
            return;
        };
        if level.is_asked_through_the_terminal() {
            level.want_changes_elsewhere(repository);
            return;
        }
        self.changes.ask(ChangesQuestion {
            level: level.identity.number,
            repository,
        });
    }

    pub(super) fn take_read_changes(&mut self, read: Result<Numbered<ReadChanges>, RecvError>) {
        let Ok(read) = read else { return };
        let read = self.changes.note(read);
        let is_outdated = self.changes.is_waiting();
        if is_outdated {
            return;
        }
        if let Some(level) = self.levels.numbered(read.level) {
            level.know_changes(read.repository, read.changes);
        }
        self.redraw_prompt();
    }
}
