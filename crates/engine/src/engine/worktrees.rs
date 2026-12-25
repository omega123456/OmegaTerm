use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

use crossbeam_channel::{Receiver, Sender, bounded};

use super::{Engine, LONGEST_WAIT_FOR_FACTS};
use crate::command_line::session::PaneInput;
use crate::command_line::session::search_path::SearchPath;
use crate::contract::events::{Event, EventReceiver};
use crate::contract::worktrees::{
    RepositoryPlace, WantedWorktree, WorktreeEvent, WorktreeFolder, WorktreeRequest,
};
use crate::worktrees::creating::Creation;
use crate::worktrees::overview::OverviewQuestion;

#[derive(Default)]
pub(super) struct WorktreeDesk {
    running: Mutex<Option<RunningCreation>>,
}

struct RunningCreation {
    _stops_when_dropped: Sender<()>,
    thread: JoinHandle<()>,
}

impl WorktreeDesk {
    fn replace(&self, next: Option<RunningCreation>) -> Option<JoinHandle<()>> {
        let mut running = self.running.lock().unwrap_or_else(PoisonError::into_inner);
        let stopped = std::mem::replace(&mut *running, next)?;
        Some(stopped.thread)
    }

    pub(super) fn stop(&self) -> Option<JoinHandle<()>> {
        self.replace(None)
    }
}

struct WorktreeSetup {
    setting: WorktreeFolder,
    home: PathBuf,
    send_event: EventReceiver,
}

impl WorktreeSetup {
    fn send(&self, event: WorktreeEvent) {
        (self.send_event)(Event::Worktrees(event));
    }

    fn read_overview(&self, place: RepositoryPlace) {
        let question = OverviewQuestion {
            place: &place,
            setting: &self.setting,
            home: &self.home,
        };
        let event = match question.answer() {
            Ok(overview) => WorktreeEvent::OverviewRead(Arc::new(overview)),
            Err(problem) => WorktreeEvent::OverviewNotRead { place, problem },
        };
        self.send(event);
    }

    fn create(&self, wanted: WantedWorktree, needs: &CreationNeeds) {
        let search_path = needs.search_path();
        let creation = Creation {
            wanted: &wanted,
            setting: &self.setting,
            home: &self.home,
            search_path: search_path.as_deref(),
            stop: &needs.stop,
        };
        let event = match creation.run() {
            Ok(worktree) => WorktreeEvent::Created { wanted, worktree },
            Err(problem) => WorktreeEvent::NotCreated { wanted, problem },
        };
        self.send(event);
    }
}

struct CreationNeeds {
    search_path: Receiver<SearchPath>,
    stop: Receiver<()>,
}

impl CreationNeeds {
    fn search_path(&self) -> Option<OsString> {
        let answer = self.search_path.recv_timeout(LONGEST_WAIT_FOR_FACTS);
        answer.unwrap_or(SearchPath::SameAsThisApp).find()
    }
}

impl Engine {
    pub(super) fn use_worktrees(&self, request: WorktreeRequest) {
        match request {
            WorktreeRequest::ReadOverview(place) => {
                let setup = self.worktree_setup();
                thread::spawn(move || setup.read_overview(place));
            }
            WorktreeRequest::Create(wanted) => self.create_worktree(wanted),
            WorktreeRequest::StopCreating => drop(self.worktree_desk.stop()),
        }
    }

    fn create_worktree(&self, wanted: WantedWorktree) {
        let (send_search_path, search_path) = bounded(1);
        self.tell(wanted.pane, PaneInput::ReportSearchPath(send_search_path));
        let (stop_sender, stop) = bounded(1);
        let setup = self.worktree_setup();
        let needs = CreationNeeds { search_path, stop };
        let thread = thread::spawn(move || setup.create(wanted, &needs));
        self.worktree_desk.replace(Some(RunningCreation {
            _stops_when_dropped: stop_sender,
            thread,
        }));
    }

    fn worktree_setup(&self) -> WorktreeSetup {
        WorktreeSetup {
            setting: self.state().settings.general.worktree_folder.clone(),
            home: self.places.home.clone(),
            send_event: Arc::clone(&self.send_event),
        }
    }
}

pub(super) fn wait_for_end_of_creation(creation: Option<JoinHandle<()>>) {
    if creation.is_some_and(|thread| thread.join().is_err()) {
        log::warn!("making a worktree stopped with a mistake");
    }
}
