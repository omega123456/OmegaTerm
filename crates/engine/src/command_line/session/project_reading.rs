use std::io;
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, RecvError, Sender, unbounded};

use super::PaneSession;
use super::events::ShownPlace;
use super::levels::{LevelNumber, ShellLevel};
use super::stages::Stage;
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
    level: LevelNumber,
    number: u64,
    folder: PathBuf,
}

#[derive(Debug)]
pub struct ReadProject {
    level: LevelNumber,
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

    fn ask(&mut self, level: &ShellLevel) {
        self.last_asked += 1;
        let _ = self.questions.send(Question {
            number: self.last_asked,
            level: level.identity.number,
            folder: level.facts.folder.clone(),
        });
    }

    fn ask_and_wait_shortly(&mut self, level: &ShellLevel) -> Option<ProjectFacts> {
        let is_folder_slow = self.last_answered < self.last_asked;
        self.ask(level);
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
            level: question.level,
            number: question.number,
            facts: ProjectFacts::read(&question.folder, &self.home),
            folder: question.folder,
        }
    }
}

impl PaneSession {
    pub(super) fn ask_for_project_at_start(&mut self) {
        if knows_its_folder_at_start(&self.setup.shell.id) {
            self.projects.ask(self.levels.current());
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

    pub(super) fn take_read_project(&mut self, read: Result<ReadProject, RecvError>) {
        let Ok(read) = read else { return };
        self.projects.last_answered = read.number;
        let is_current = self.levels.is_current(read.level);
        let Some(level) = self.levels.numbered(read.level) else {
            return;
        };
        if read.folder != level.facts.folder {
            return;
        }
        let has_new_branch = read.facts.branch != level.facts.place.branch;
        let shows_prompt = level.fish.is_some() && matches!(level.stage, Stage::Typing);
        level.facts.place = read.facts;
        self.report_place();
        if is_current && has_new_branch && shows_prompt {
            self.refresh_prompt();
            self.note_change();
        }
    }

    pub(super) fn report_place(&mut self) {
        let level = self.levels.shown();
        self.events.place_changed(ShownPlace {
            server: level.identity.location.server_name(),
            folder: level.facts.shown_folder.clone(),
            project: level.facts.place.project.clone(),
            branch: level.facts.place.branch.clone(),
        });
    }
}
