use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, RecvError, Sender, unbounded};

use super::PaneSession;
use super::stages::Stage;
use crate::contract::events::PaneEvent;
use crate::project::{ProjectFacts, knows_its_folder_at_start};

const THREAD_NAME: &str = "project";
const TIME_FOR_A_FAST_FOLDER: Duration = Duration::from_millis(10);

pub struct ProjectReader {
    questions: Sender<Question>,
    answers: Receiver<ReadProject>,
    last_asked: u64,
    last_answered: u64,
}

struct Question {
    number: u64,
    folder: PathBuf,
}

#[derive(Debug)]
pub struct ReadProject {
    number: u64,
    folder: PathBuf,
    facts: ProjectFacts,
}

impl ProjectReader {
    pub fn start(home: PathBuf) -> io::Result<Self> {
        let (questions, asked) = unbounded();
        let (send_answer, answers) = unbounded();
        thread::Builder::new()
            .name(THREAD_NAME.into())
            .spawn(move || {
                while let Some(question) = newest_question(&asked) {
                    let _ = send_answer.send(question.answered(&home));
                }
            })?;
        Ok(Self {
            questions,
            answers,
            last_asked: 0,
            last_answered: 0,
        })
    }

    pub fn answers(&self) -> Receiver<ReadProject> {
        self.answers.clone()
    }

    pub fn ask(&mut self, folder: &Path) {
        self.last_asked += 1;
        let _ = self.questions.send(Question {
            number: self.last_asked,
            folder: folder.into(),
        });
    }

    fn ask_and_wait_shortly(&mut self, folder: &Path) -> Option<ProjectFacts> {
        let is_folder_slow = self.last_answered < self.last_asked;
        self.ask(folder);
        if is_folder_slow {
            return None;
        }
        let deadline = Instant::now() + TIME_FOR_A_FAST_FOLDER;
        let answer = self.answers.recv_deadline(deadline).ok()?;
        self.last_answered = answer.number;
        Some(answer.facts)
    }
}

fn newest_question(asked: &Receiver<Question>) -> Option<Question> {
    let first = asked.recv().ok()?;
    Some(asked.try_iter().last().unwrap_or(first))
}

impl Question {
    fn answered(self, home: &Path) -> ReadProject {
        ReadProject {
            number: self.number,
            facts: ProjectFacts::read(&self.folder, home),
            folder: self.folder,
        }
    }
}

impl PaneSession {
    pub(super) fn ask_for_project_at_start(&mut self) {
        if knows_its_folder_at_start(&self.setup.shell.id) {
            self.projects.ask(&self.facts.folder);
        }
    }

    pub(super) fn use_folder(&mut self, folder: PathBuf) {
        let has_moved = folder != self.facts.folder;
        if has_moved {
            self.facts.folder.clone_from(&folder);
            self.events.folder_changed(folder);
        }
        if self.is_wsl() {
            self.use_project(ProjectFacts::in_linux(&self.facts.folder));
            return;
        }
        if let Some(facts) = self.projects.ask_and_wait_shortly(&self.facts.folder) {
            self.use_project(facts);
            return;
        }
        let has_no_facts_yet = has_moved || self.facts.place.project.is_none();
        if has_no_facts_yet {
            let home = &self.setup.places.home;
            self.use_project(ProjectFacts::without_reading(&self.facts.folder, home));
        }
    }

    pub(super) fn take_read_project(&mut self, read: Result<ReadProject, RecvError>) {
        let Ok(read) = read else { return };
        self.projects.last_answered = read.number;
        if read.folder != self.facts.folder {
            return;
        }
        let has_new_branch = read.facts.branch != self.facts.place.branch;
        self.use_project(read.facts);
        let shows_prompt = self.fish.is_some() && matches!(self.stage, Stage::Typing);
        if has_new_branch && shows_prompt {
            self.refresh_prompt();
            self.note_change();
        }
    }

    fn use_project(&mut self, facts: ProjectFacts) {
        let before = std::mem::replace(&mut self.facts.place, facts.clone());
        if facts.project != before.project {
            self.events.send(PaneEvent::ProjectChanged(facts.project));
        }
        if facts.branch != before.branch {
            self.events.send(PaneEvent::BranchChanged(facts.branch));
        }
    }
}
