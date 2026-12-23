use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime};

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, bounded};
use thiserror::Error;

use super::agent_watch::WatchMessage;
use super::{EngineState, SessionPlaces, lock};
use crate::agents::catalogue::{Catalogue, CatalogueError};
use crate::agents::programs::SystemPrograms;
use crate::agents::rule_updates::{Publisher, RuleUpdates};
use crate::agents::rules::{RuleFolders, RuleLibrary};
use crate::agents::tracker::{AgentKnowledge, AgentTracker};

const TIME_BETWEEN_LOOKS_FOR_NEW_RULES: Duration = Duration::from_hours(1);

#[derive(Debug, Error)]
pub(super) enum WatchError {
    #[error("the list of agents can't be read: {0}")]
    Catalogue(#[from] CatalogueError),
    #[error("running programs can't be listed: {0}")]
    Programs(#[from] sysinfo::Error),
}

pub(super) struct AgentRules {
    catalogue: Arc<Catalogue>,
    folders: RuleFolders,
}

pub(super) struct RuleRefresh {
    _ends_when_dropped: Sender<()>,
}

pub(super) struct RefreshSetup {
    pub places: SessionPlaces,
    pub publisher: Publisher,
    pub state: Arc<Mutex<EngineState>>,
    pub watch: Sender<WatchMessage>,
}

struct Refresher {
    rules: AgentRules,
    updates: RuleUpdates,
    state: Arc<Mutex<EngineState>>,
    watch: Sender<WatchMessage>,
}

impl AgentRules {
    pub fn load(places: &SessionPlaces) -> Result<Self, WatchError> {
        let catalogue = Catalogue::load(&places.bundled.agents())?;
        Ok(Self {
            catalogue: Arc::new(catalogue),
            folders: RuleFolders::new(&places.bundled, &places.folders),
        })
    }

    fn library(&self) -> RuleLibrary {
        let library = RuleLibrary::load(&self.catalogue, &self.folders);
        for problem in library.problems() {
            log::warn!("agent rules in {}: {}", problem.file, problem.reason);
        }
        library
    }

    pub fn tracker(&self) -> Result<AgentTracker, WatchError> {
        let programs = SystemPrograms::new()?;
        let knowledge = AgentKnowledge {
            catalogue: Arc::clone(&self.catalogue),
            library: self.library(),
        };
        Ok(AgentTracker::new(knowledge, Box::new(programs)))
    }

    fn updates_from(&self, publisher: Publisher, places: &SessionPlaces) -> RuleUpdates {
        RuleUpdates::new(Arc::clone(&self.catalogue), &places.folders, publisher)
    }
}

impl RuleRefresh {
    pub fn start(setup: RefreshSetup) -> Self {
        let (ends_when_dropped, is_over) = bounded(0);
        thread::spawn(move || refresh_until(setup, &is_over));
        Self {
            _ends_when_dropped: ends_when_dropped,
        }
    }
}

fn refresh_until(setup: RefreshSetup, is_over: &Receiver<()>) {
    match Refresher::new(setup) {
        Ok(refresher) => refresher.run(is_over),
        Err(error) => log::error!("agent rules can't be kept current: {error}"),
    }
}

impl Refresher {
    fn new(setup: RefreshSetup) -> Result<Self, WatchError> {
        let rules = AgentRules::load(&setup.places)?;
        Ok(Self {
            updates: rules.updates_from(setup.publisher, &setup.places),
            rules,
            state: setup.state,
            watch: setup.watch,
        })
    }

    fn run(&self, is_over: &Receiver<()>) {
        self.refresh();
        while self.waits_in_vain(is_over) {
            self.refresh();
        }
    }

    fn waits_in_vain(&self, is_over: &Receiver<()>) -> bool {
        is_over.recv_timeout(TIME_BETWEEN_LOOKS_FOR_NEW_RULES) == Err(RecvTimeoutError::Timeout)
    }

    fn refresh(&self) {
        let settings = lock(&self.state).settings.terminal.clone();
        let result = self.updates.install_if_due(&settings, SystemTime::now());
        match result {
            Ok(installed) if installed.agents.is_empty() => {}
            Ok(_) => self.use_new_rules(),
            Err(problem) => log::info!("no new agent rules: {problem}"),
        }
    }

    fn use_new_rules(&self) {
        let message = WatchMessage::UseRules(self.rules.library());
        let _ = self.watch.send(message);
    }
}
