use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crossbeam_channel::RecvError;

use super::PaneSession;
use super::background_reading::{BackgroundReader, Numbered};
use super::events::ShownPlace;
use super::levels::{LevelNumber, ShellLevel};
use crate::project::{ProjectFacts, knows_its_folder_at_start};

const THREAD_NAME: &str = "project";
const TIME_FOR_A_FAST_FOLDER: Duration = Duration::from_millis(10);

pub struct FolderQuestion {
    level: LevelNumber,
    folder: PathBuf,
}

impl FolderQuestion {
    fn about(level: &ShellLevel) -> Self {
        Self {
            level: level.identity.number,
            folder: level.facts.folder.clone(),
        }
    }
}

#[derive(Debug)]
pub struct ReadProject {
    level: LevelNumber,
    folder: PathBuf,
    facts: ProjectFacts,
}

pub type ProjectReader = BackgroundReader<FolderQuestion, ReadProject>;

pub fn start_project_reader(home: PathBuf) -> io::Result<ProjectReader> {
    BackgroundReader::start(THREAD_NAME, move |question: FolderQuestion| ReadProject {
        level: question.level,
        facts: ProjectFacts::read(&question.folder, &home),
        folder: question.folder,
    })
}

impl ProjectReader {
    fn ask_and_wait_shortly(&mut self, level: &ShellLevel) -> Option<ProjectFacts> {
        let is_folder_slow = self.is_waiting();
        self.ask(FolderQuestion::about(level));
        if is_folder_slow {
            return None;
        }
        let answer = self.answer_before(Instant::now() + TIME_FOR_A_FAST_FOLDER)?;
        Some(answer.facts)
    }
}

impl PaneSession {
    pub(super) fn ask_for_project_at_start(&mut self) {
        if knows_its_folder_at_start(&self.setup.shell.id) {
            let question = FolderQuestion::about(self.levels.current());
            self.projects.ask(question);
        }
    }

    pub(super) fn use_folder(&mut self, folder: PathBuf) {
        let level = self.levels.current_mut();
        let is_saved = level.identity.number == LevelNumber::FIRST;
        if folder != level.facts.folder {
            level.facts.folder.clone_from(&folder);
            is_saved.then(|| self.events.folder_changed(folder));
        }
        if level.is_asked_through_the_terminal() {
            level.know_place_elsewhere();
            self.report_place();
            return;
        }
        level.facts.place = self
            .projects
            .ask_and_wait_shortly(level)
            .unwrap_or_else(|| level.facts.expected_place(&self.setup.places.home));
        self.report_place();
    }

    pub(super) fn take_read_project(&mut self, read: Result<Numbered<ReadProject>, RecvError>) {
        let Ok(read) = read else { return };
        let read = self.projects.note(read);
        let is_current = self.levels.is_current(read.level);
        let Some(level) = self.levels.numbered(read.level) else {
            return;
        };
        if read.folder != level.facts.folder {
            return;
        }
        let is_new_repository = level.facts.place.repository() != read.facts.repository();
        level.facts.place = read.facts.keeping_the_refusal_of(&level.facts.place);
        self.report_place();
        if !is_current {
            return;
        }
        self.redraw_prompt();
        if is_new_repository {
            self.ask_for_changes();
        }
    }

    pub(super) fn report_place(&mut self) {
        let level = self.levels.shown();
        self.events.place_changed(ShownPlace {
            server: level.identity.location.server_name(),
            split: self.server_split(),
            folder: level.facts.shown_folder.clone(),
            repository: level.facts.place.place.clone(),
            refusal: level.facts.place.refusal.clone(),
            project: level.facts.place.project.clone(),
            branch: level.facts.place.branch.clone(),
        });
    }
}
