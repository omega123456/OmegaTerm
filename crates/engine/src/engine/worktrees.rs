use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender, bounded};

use super::{Engine, LONGEST_WAIT_FOR_FACTS, wait_for_end_of};
use crate::background_programs::is_stopped;
use crate::command_line::session::PaneInput;
use crate::command_line::session::search_path::SearchPath;
use crate::contract::events::{Event, EventReceiver};
use crate::contract::worktrees::{
    CreatedWorktree, RepositoryPlace, WantedRemoval, WantedWorktree, WorktreeEntry, WorktreeEvent,
    WorktreeFolder, WorktreeListRound, WorktreeProblem, WorktreeRequest,
};
use crate::worktrees::checking::WorktreeQuestion;
use crate::worktrees::checking_round::read_lists;
use crate::worktrees::creating::Creation;
use crate::worktrees::overview::OverviewQuestion;
use crate::worktrees::removing::{Removal, RemovalRule};

const LONGEST_WAIT_FOR_FISH: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(super) struct WorktreeDesk {
    running: Mutex<Option<RunningCreation>>,
    reading: Mutex<Option<ListReading>>,
    clean_removal: Mutex<Option<JoinHandle<()>>>,
}

struct ListReading {
    _stops_when_dropped: Sender<()>,
    read: ListRead,
}

#[derive(Clone)]
struct ListRead {
    stop: Receiver<()>,
    round: Option<WorktreeListRound>,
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

    fn replace_list_reading(&self, next: Option<ListReading>) {
        let mut reading = self.reading.lock().unwrap_or_else(PoisonError::into_inner);
        *reading = next;
    }

    fn read_for(&self, round: WorktreeListRound) -> Option<ListRead> {
        let reading = self.reading.lock().unwrap_or_else(PoisonError::into_inner);
        let current = reading
            .as_ref()
            .filter(|reading| reading.read.round == Some(round))?;
        Some(current.read.clone())
    }

    pub(super) fn stop_list_reading(&self) {
        self.replace_list_reading(None);
    }

    fn keep_clean_removal(&self, removal: JoinHandle<()>) {
        let mut running = self
            .clean_removal
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *running = Some(removal);
    }

    pub(super) fn take_clean_removal(&self) -> Option<JoinHandle<()>> {
        self.clean_removal
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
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
        let event = match self.created(&wanted, needs) {
            Ok(worktree) => WorktreeEvent::Created { wanted, worktree },
            Err(problem) => WorktreeEvent::NotCreated { wanted, problem },
        };
        self.send(event);
    }

    fn created(
        &self,
        wanted: &WantedWorktree,
        needs: &CreationNeeds,
    ) -> Result<CreatedWorktree, WorktreeProblem> {
        let search_path = needs.search_path();
        if is_stopped(&needs.stop) {
            return Err(WorktreeProblem::Stopped);
        }
        let creation = Creation {
            wanted,
            setting: &self.setting,
            home: &self.home,
            search_path: search_path.as_deref(),
            stop: &needs.stop,
        };
        creation.run()
    }
}

impl WorktreeSetup {
    fn check(&self, main_folder: &Path, worktree: &WorktreeEntry) {
        let question = WorktreeQuestion {
            main_folder,
            worktree,
        };
        self.send(WorktreeEvent::Checked(question.answer()));
    }

    fn remove(&self, wanted: WantedRemoval, rule: RemovalRule) {
        let removal = Removal {
            rule,
            wanted: &wanted,
            setting: &self.setting,
            home: &self.home,
        };
        let event = match removal.run() {
            Ok(branch) => WorktreeEvent::Removed { wanted, branch },
            Err(problem) => WorktreeEvent::NotRemoved { wanted, problem },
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
        answer
            .unwrap_or(SearchPath::SameAsThisApp)
            .find(LONGEST_WAIT_FOR_FISH, &self.stop)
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
            WorktreeRequest::ReadList(place) => self.read_worktree_lists(vec![place], None),
            WorktreeRequest::ReadLists(places) => self.read_worktree_lists(places, None),
            WorktreeRequest::ReadListsFor { round, places } => {
                self.read_worktree_lists(places, Some(round));
            }
            WorktreeRequest::RetryListFor { round, place } => self.retry_list_reading(round, place),
            WorktreeRequest::StopReadingLists => self.worktree_desk.stop_list_reading(),
            WorktreeRequest::Check {
                main_folder,
                worktree,
            } => {
                let setup = self.worktree_setup();
                thread::spawn(move || setup.check(&main_folder, &worktree));
            }
            WorktreeRequest::Remove(wanted) => self.remove_worktree(wanted),
            WorktreeRequest::RemoveIfAllInMain(wanted) => self.remove_clean_worktree(wanted),
        }
    }

    fn read_worktree_lists(&self, places: Vec<RepositoryPlace>, round: Option<WorktreeListRound>) {
        let (stop_sender, stop) = bounded(1);
        let read = ListRead { stop, round };
        self.worktree_desk.replace_list_reading(Some(ListReading {
            _stops_when_dropped: stop_sender,
            read: read.clone(),
        }));
        self.start_list_reading(places, read);
    }

    fn retry_list_reading(&self, round: WorktreeListRound, place: RepositoryPlace) {
        let Some(read) = self.worktree_desk.read_for(round) else {
            return;
        };
        self.start_list_reading(vec![place], read);
    }

    fn start_list_reading(&self, places: Vec<RepositoryPlace>, read: ListRead) {
        let ListRead { stop, round } = read;
        let send_event = Arc::clone(&self.send_event);
        let send = move |answer| send_event(list_answer(round, answer));
        thread::spawn(move || read_lists(places, &stop, send));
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

    fn remove_clean_worktree(&self, wanted: WantedRemoval) {
        let setup = self.worktree_setup();
        let removal = thread::spawn(move || setup.remove(wanted, RemovalRule::OnlyIfAllInMain));
        self.worktree_desk.keep_clean_removal(removal);
    }

    fn remove_worktree(&self, wanted: WantedRemoval) {
        let closing_panes = self.state().close_and_take(&wanted.panes);
        let setup = self.worktree_setup();
        thread::spawn(move || {
            wait_for_end_of(closing_panes);
            setup.remove(wanted, RemovalRule::AsAgreed);
        });
    }

    fn worktree_setup(&self) -> WorktreeSetup {
        WorktreeSetup {
            setting: self.state().settings.general.worktree_folder.clone(),
            home: self.places.home.clone(),
            send_event: Arc::clone(&self.send_event),
        }
    }
}

fn list_answer(round: Option<WorktreeListRound>, answer: WorktreeEvent) -> Event {
    match round {
        Some(round) => Event::WorktreeListAnswer { round, answer },
        None => Event::Worktrees(answer),
    }
}

pub(super) fn wait_for_end_of_creation(creation: Option<JoinHandle<()>>) {
    wait_for_worktree_job(creation, "making a worktree stopped with a mistake");
}

pub(super) fn wait_for_end_of_clean_removal(removal: Option<JoinHandle<()>>) {
    wait_for_worktree_job(removal, "removing a clean worktree stopped with a mistake");
}

fn wait_for_worktree_job(job: Option<JoinHandle<()>>, message: &str) {
    if job.is_some_and(|thread| thread.join().is_err()) {
        log::warn!("{message}");
    }
}
