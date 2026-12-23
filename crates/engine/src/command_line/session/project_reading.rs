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

struct ReadingWorker {
    home: PathBuf,
    asked: Receiver<Question>,
    send_answer: Sender<ReadProject>,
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
        let worker = ReadingWorker {
            home,
            asked,
            send_answer,
        };
        thread::Builder::new()
            .name(THREAD_NAME.into())
            .spawn(move || worker.run())?;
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

impl ReadingWorker {
    fn run(self) {
        while let Some(question) = self.newest_question() {
            let _ = self.send_answer.send(self.answer_to(question));
        }
    }

    fn newest_question(&self) -> Option<Question> {
        let first = self.asked.recv().ok()?;
        Some(self.asked.try_iter().last().unwrap_or(first))
    }

    fn answer_to(&self, question: Question) -> ReadProject {
        ReadProject {
            number: question.number,
            facts: ProjectFacts::read(&question.folder, &self.home),
            folder: question.folder,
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
        if folder != self.facts.folder {
            self.facts.folder.clone_from(&folder);
            self.events.folder_changed(folder);
        }
        if self.is_wsl() {
            self.use_project(ProjectFacts::in_linux(&self.facts.folder));
            return;
        }
        let folder = &self.facts.folder;
        let home = &self.setup.places.home;
        let facts = self
            .projects
            .ask_and_wait_shortly(folder)
            .unwrap_or_else(|| self.facts.place.expected_in(folder, home));
        self.use_project(facts);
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
