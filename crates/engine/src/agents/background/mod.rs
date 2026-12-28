pub mod rules;
pub mod shown;

mod read_files;
mod records;
mod starters;

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use super::catalogue::Catalogue;
use super::programs::{ProgramSource, SystemPrograms};
use super::resumable::AgentLogin;
use super::tracker::Moment;
use crate::contract::background_agents::{BackgroundAgent, BackgroundAgentId};
use crate::contract::layout::PaneAgent;

use records::{KeptSession, RecordSearch, RunningSession, SessionRecords};
pub use starters::SeenConversations;
use starters::{StarterSearch, Starters};

const TIME_BETWEEN_LOOKS: Duration = Duration::from_secs(1);

pub struct BackgroundAgents {
    catalogue: Arc<Catalogue>,
    home: PathBuf,
    logins: Vec<AgentLogin>,
    records: SessionRecords,
    starters: Starters,
    running: Vec<RunningSession>,
    kept: HashMap<PathBuf, Vec<KeptSession>>,
    first_look: Option<SystemTime>,
    last_look: Option<Instant>,
    next_look: Option<Instant>,
    last_list: Vec<BackgroundAgent>,
}

pub struct BackgroundSight<'pass> {
    pub programs: &'pass dyn ProgramSource,
    pub conversations: SeenConversations,
    pub attached: HashSet<BackgroundAgentId>,
    pub has_open_view: bool,
    pub moment: Moment,
}

impl BackgroundSight<'_> {
    fn is_empty(&self) -> bool {
        let seen = &self.conversations;
        let has_no_conversation = seen.in_open_panes.is_empty() && seen.in_closed_panes.is_empty();
        has_no_conversation && !self.has_open_view
    }
}

impl BackgroundAgents {
    pub fn new(catalogue: Arc<Catalogue>, home: PathBuf) -> Self {
        let mut agents = Self {
            catalogue: Arc::clone(&catalogue),
            home,
            logins: Vec::new(),
            records: SessionRecords::default(),
            starters: Starters::default(),
            running: Vec::new(),
            kept: HashMap::new(),
            first_look: None,
            last_look: None,
            next_look: None,
            last_list: Vec::new(),
        };
        for description in catalogue.descriptions() {
            let rules = catalogue.resume_rules(&description.id);
            let folder = rules.map(|rules| rules.login.default_folder(&agents.home));
            let login = folder.map(|folder| AgentLogin::in_folder(&description.id, folder));
            agents.look_in(login.as_slice());
        }
        agents
    }

    pub fn look_in(&mut self, logins: &[AgentLogin]) {
        let beside = logins.iter().flat_map(|login| self.logins_beside(login));
        let all_logins: Vec<AgentLogin> = logins.iter().cloned().chain(beside).collect();
        for login in &all_logins {
            self.add_login(login);
        }
    }

    fn add_login(&mut self, login: &AgentLogin) {
        let Some(rules) = self.catalogue.resume_rules(&login.agent) else {
            return;
        };
        let can_run_in_background = self.catalogue.background_rules(&login.agent).is_some();
        let checked = AgentLogin {
            agent: login.agent.clone(),
            login: rules.login.login_in(login.login.folder.clone(), &self.home),
        };
        if can_run_in_background && !self.logins.contains(&checked) {
            self.logins.push(checked);
        }
    }

    fn logins_beside(&self, login: &AgentLogin) -> Vec<AgentLogin> {
        let rules = self.catalogue.background_rules(&login.agent);
        let folder = &login.login.folder;
        let Some((rules, parent)) = rules.zip(folder.parent()) else {
            return Vec::new();
        };
        if parent == self.home {
            return Vec::new();
        }
        entries_in(parent)
            .into_iter()
            .filter(|folder| rules.records_in(folder).is_dir())
            .map(|folder| AgentLogin::in_folder(&login.agent, folder))
            .collect()
    }

    pub fn conversation_of(&self, session: &BackgroundAgentId) -> Option<&str> {
        self.running_session(session)
            .map(|running| running.conversation.as_str())
    }

    fn running_session(&self, session: &BackgroundAgentId) -> Option<&RunningSession> {
        self.running.iter().find(|running| running.id == *session)
    }

    pub const fn next_look(&self) -> Option<Instant> {
        self.next_look
    }

    pub fn look(&mut self, sight: &BackgroundSight<'_>) -> Option<Vec<BackgroundAgent>> {
        let now = sight.moment.instant;
        self.first_look.get_or_insert(sight.moment.clock);
        if sight.is_empty() {
            self.next_look = None;
            return self.report(Vec::new());
        }
        let earliest = self
            .last_look
            .map(|last_look| last_look + TIME_BETWEEN_LOOKS);
        if let Some(earliest) = earliest.filter(|earliest| now < *earliest) {
            self.next_look = Some(earliest);
            return None;
        }
        self.last_look = Some(now);
        self.running = self.running_sessions(sight.programs);
        self.kept.clear();
        self.look_up_starters(now);
        let list = self.waiting_agents(sight);
        let must_go_on = !list.is_empty() || self.may_still_find_a_starter(now);
        self.next_look = must_go_on.then(|| now + TIME_BETWEEN_LOOKS);
        self.report(list)
    }

    fn report(&mut self, list: Vec<BackgroundAgent>) -> Option<Vec<BackgroundAgent>> {
        if list == self.last_list {
            return None;
        }
        self.last_list.clone_from(&list);
        Some(list)
    }

    fn running_sessions(&mut self, programs: &dyn ProgramSource) -> Vec<RunningSession> {
        let catalogue = &self.catalogue;
        let records = &mut self.records;
        let logins = self.logins.iter();
        logins
            .filter_map(|login| {
                Some(RecordSearch {
                    login,
                    rules: catalogue.background_rules(&login.agent)?,
                    programs,
                })
            })
            .flat_map(|search| records.running_in(&search))
            .collect()
    }

    fn look_up_starters(&mut self, now: Instant) {
        for session in &self.running {
            let rules = self.catalogue.background_rules(&session.id.agent);
            let transcripts = rules.map(|rules| rules.transcripts_in(&session.login.folder));
            self.starters.look_up(&StarterSearch {
                session,
                transcripts: transcripts.as_deref(),
                now,
            });
        }
    }

    fn may_still_find_a_starter(&self, now: Instant) -> bool {
        self.running
            .iter()
            .any(|session| self.starters.may_still_appear(&session.id, now))
    }

    fn waiting_agents(&self, sight: &BackgroundSight<'_>) -> Vec<BackgroundAgent> {
        let mut waiting: Vec<BackgroundAgent> = self
            .running
            .iter()
            .filter(|session| !sight.attached.contains(&session.id))
            .filter_map(|session| self.waiting_agent(session, &sight.conversations))
            .collect();
        waiting.sort_by(|one, other| (one.started, &one.id).cmp(&(other.started, &other.id)));
        waiting
    }

    fn waiting_agent(
        &self,
        session: &RunningSession,
        seen: &SeenConversations,
    ) -> Option<BackgroundAgent> {
        let starter = self.starters.starter_of(&session.id, seen)?;
        let agent = &session.id.agent;
        let description = self
            .catalogue
            .descriptions()
            .find(|description| description.id == *agent)?;
        Some(BackgroundAgent {
            attached: PaneAgent {
                agent: agent.clone(),
                launcher: self.catalogue.program_to_resume(agent)?,
                conversation: Some(session.conversation.clone()),
                login_folder: session.id.login_folder.clone(),
                background_session: Some(session.id.session.clone()),
            },
            id: session.id.clone(),
            name: session
                .name
                .clone()
                .unwrap_or_else(|| description.name.clone()),
            description: Arc::clone(description),
            folder: session.folder.clone(),
            starter,
            status: session.status,
            started: session.started,
            is_new: self
                .first_look
                .is_some_and(|first_look| session.started >= first_look),
        })
    }
}

pub struct RunningAgents<'engine> {
    catalogue: &'engine Catalogue,
    home: &'engine Path,
}

impl<'engine> RunningAgents<'engine> {
    pub const fn of(catalogue: &'engine Catalogue, home: &'engine Path) -> Self {
        Self { catalogue, home }
    }

    pub fn contains(&self, session: &BackgroundAgentId) -> bool {
        self.is_running(session).unwrap_or_default()
    }

    fn is_running(&self, session: &BackgroundAgentId) -> Option<bool> {
        let login_rules = &self.catalogue.resume_rules(&session.agent)?.login;
        let folder = session.login_folder.clone();
        let folder = folder.unwrap_or_else(|| login_rules.default_folder(self.home));
        let login = AgentLogin {
            agent: session.agent.clone(),
            login: login_rules.login_in(folder, self.home),
        };
        let running = SessionRecords::default().running_in(&RecordSearch {
            login: &login,
            rules: self.catalogue.background_rules(&session.agent)?,
            programs: &SystemPrograms::new().ok()?,
        });
        Some(running.iter().any(|running| running.id == *session))
    }
}

fn entries_in(parent: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(parent) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect()
}
