use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime};

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, bounded};
use thiserror::Error;

use super::agent_watch::{AgentWatch, WatchMessage, WatchSetup};
use super::{EngineState, SessionPlaces, lock};
use crate::agents::catalogue::{Catalogue, CatalogueError};
use crate::agents::programs::SystemPrograms;
use crate::agents::rule_updates::{Publisher, RuleUpdates};
use crate::agents::rules::{RuleFolders, RuleLibrary};
use crate::agents::tracker::{AgentKnowledge, AgentTracker};
use crate::contract::events::EventReceiver;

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
    pub updates: RuleUpdates,
    pub state: Arc<Mutex<EngineState>>,
    pub watch: Sender<WatchMessage>,
}

struct Refresher {
    rules: AgentRules,
    setup: RefreshSetup,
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

    pub fn watch(
        &self,
        state: Arc<Mutex<EngineState>>,
        send_event: EventReceiver,
    ) -> Result<AgentWatch, WatchError> {
        let programs = SystemPrograms::new()?;
        let knowledge = AgentKnowledge {
            catalogue: Arc::clone(&self.catalogue),
            library: self.library(),
        };
        Ok(AgentWatch::start(WatchSetup {
            tracker: AgentTracker::new(knowledge, Box::new(programs)),
            state,
            send_event,
        }))
    }

    pub fn updates_from(&self, publisher: Publisher, places: &SessionPlaces) -> RuleUpdates {
        RuleUpdates::new(Arc::clone(&self.catalogue), &places.folders, publisher)
    }
}

impl RuleRefresh {
    pub fn start(rules: AgentRules, setup: RefreshSetup) -> Self {
        let (ends_when_dropped, is_over) = bounded(0);
        let refresher = Refresher { rules, setup };
        thread::spawn(move || refresher.run(&is_over));
        Self {
            _ends_when_dropped: ends_when_dropped,
        }
    }
}

impl Refresher {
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
        let settings = lock(&self.setup.state).settings.terminal.clone();
        let result = self
            .setup
            .updates
            .install_if_due(&settings, SystemTime::now());
        match result {
            Ok(installed) if installed.agents.is_empty() => {}
            Ok(_) => self.use_new_rules(),
            Err(problem) => log::info!("no new agent rules: {problem}"),
        }
    }

    fn use_new_rules(&self) {
        let message = WatchMessage::UseRules(self.rules.library());
        let _ = self.setup.watch.send(message);
    }
}
