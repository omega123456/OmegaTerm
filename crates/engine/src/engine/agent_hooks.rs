use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::agents::catalogue::Catalogue;
use crate::agents::hooks::HookText;
use crate::agents::hooks::installer::{HookChange, HookInstaller, HookProblem};
use crate::agents::resumable::AgentLogin;
use crate::contract::agent_hooks::{
    AgentHook, AgentHookRequest, HookAnswer, HookState, RememberedHook,
};
use crate::contract::agents::{AgentDescription, AgentId};
use crate::contract::events::{Event, EventReceiver};
use crate::contract::problems::Problem;
use crate::folders::AppCopy;
use crate::settings::remembered_state_file::RememberedStateFile;

pub(super) struct HookPlaces {
    pub home: PathBuf,
    pub templates: PathBuf,
    pub remembered: Arc<Mutex<RememberedStateFile>>,
}

pub(super) struct AgentHooks {
    places: HookPlaces,
    catalogue: Arc<Catalogue>,
    seen: Mutex<SeenAgents>,
    send_event: EventReceiver,
}

#[derive(Default)]
struct SeenAgents {
    running: BTreeSet<AgentId>,
    problems: BTreeMap<AgentId, String>,
}

impl AgentHooks {
    pub fn new(places: HookPlaces, catalogue: Arc<Catalogue>, send_event: EventReceiver) -> Self {
        Self {
            places,
            catalogue,
            seen: Mutex::default(),
            send_event,
        }
    }

    pub fn start(&self) {
        let is_installed_copy = env::current_exe()
            .is_ok_and(|program| AppCopy::of_program(&program) == AppCopy::Installed);
        if is_installed_copy {
            self.update_added_hooks();
        }
        self.report();
    }

    fn update_added_hooks(&self) {
        let remembered = self.remembered().state().agent_hooks.clone();
        let added = remembered
            .into_iter()
            .filter(|(_, hook)| hook.answer == Some(HookAnswer::Added));
        for (agent, hook) in added {
            let order = HookOrder {
                agent: &agent,
                change: HookChange::Update,
            };
            self.change(&hook.login_folders, order);
        }
    }

    pub fn answer(&self, request: AgentHookRequest) {
        match request {
            AgentHookRequest::Add(agent) => self.change_everywhere(&agent, HookChange::Add),
            AgentHookRequest::Remove(agent) => self.change_everywhere(&agent, HookChange::Remove),
            AgentHookRequest::Decline(agent) => {
                self.remember_answer(&agent, HookAnswer::Declined);
            }
        }
        self.report();
    }

    pub fn note_logins(&self, logins: Vec<AgentLogin>) {
        for found in logins {
            self.note_login(found);
        }
        self.report();
    }

    fn note_login(&self, found: AgentLogin) {
        let agent = found.agent;
        self.seen().running.insert(agent.clone());
        let must_be_remembered = self.catalogue.hook_rules(&agent).is_some()
            || self.catalogue.background_rules(&agent).is_some();
        if !must_be_remembered {
            return;
        }
        let mut hook = self.remembered_hook(&agent);
        let is_new = hook.login_folders.insert(found.login.folder.clone());
        let must_add = is_new && hook.answer == Some(HookAnswer::Added);
        self.remember(&agent, hook);
        if must_add {
            let order = HookOrder {
                agent: &agent,
                change: HookChange::Add,
            };
            self.change(&[found.login.folder].into(), order);
        }
    }

    pub fn known_background_logins(&self) -> Vec<AgentLogin> {
        let remembered = self.remembered().state().agent_hooks.clone();
        let mut logins = Vec::new();
        for (agent, hook) in remembered {
            let folders = hook.login_folders.into_iter();
            logins.extend(folders.map(|folder| AgentLogin::in_folder(&agent, folder)));
        }
        logins
    }

    fn change_everywhere(&self, agent: &AgentId, change: HookChange) {
        let mut folders = self.remembered_hook(agent).login_folders;
        folders.extend(self.default_folder(agent));
        let has_changed = self.change(&folders, HookOrder { agent, change });
        let hook = RememberedHook {
            login_folders: folders,
            ..self.remembered_hook(agent)
        };
        self.remember(agent, hook);
        let answer = match change {
            HookChange::Add | HookChange::Update => HookAnswer::Added,
            HookChange::Remove => HookAnswer::Declined,
        };
        if has_changed {
            self.remember_answer(agent, answer);
        }
    }

    fn change(&self, folders: &BTreeSet<PathBuf>, order: HookOrder<'_>) -> bool {
        let outcome = folders
            .iter()
            .try_for_each(|folder| self.change_in(folder, order));
        let problem = outcome.err().map(|problem| problem.to_string());
        self.seen().problems.remove(order.agent);
        if let Some(reason) = problem {
            let mut seen = self.seen();
            seen.problems.insert(order.agent.clone(), reason.clone());
            drop(seen);
            (self.send_event)(Event::ProblemFound(Problem::AgentHookNotChanged { reason }));
            return false;
        }
        true
    }

    fn change_in(&self, login_folder: &Path, order: HookOrder<'_>) -> Result<(), HookProblem> {
        let program = env::current_exe().ok();
        let rules = self.catalogue.hook_rules(order.agent);
        let Some((program, rules)) = program.zip(rules) else {
            return Ok(());
        };
        let text = HookText::new(&program, order.agent);
        let installer = HookInstaller {
            rules,
            templates: &self.places.templates,
            text: &text.answering_as(rules),
        };
        installer.change_in(login_folder, order.change)
    }

    fn default_folder(&self, agent: &AgentId) -> Option<PathBuf> {
        let rules = self.catalogue.resume_rules(agent)?;
        Some(rules.login.default_folder(&self.places.home)).filter(|folder| folder.is_dir())
    }

    fn remember_answer(&self, agent: &AgentId, answer: HookAnswer) {
        let hook = RememberedHook {
            answer: Some(answer),
            ..self.remembered_hook(agent)
        };
        self.remember(agent, hook);
    }

    fn remembered_hook(&self, agent: &AgentId) -> RememberedHook {
        let remembered = self.remembered();
        let hook = remembered.state().agent_hooks.get(agent);
        hook.cloned().unwrap_or_default()
    }

    fn remember(&self, agent: &AgentId, hook: RememberedHook) {
        if let Err(error) = self.remembered().remember_hook(agent, hook) {
            log::warn!("state.toml can't be saved: {error}");
        }
    }

    fn report(&self) {
        let hooks = self
            .catalogue
            .descriptions()
            .filter_map(|description| self.hook_of(description))
            .collect();
        (self.send_event)(Event::AgentHooksChanged(hooks));
    }

    fn hook_of(&self, description: &AgentDescription) -> Option<AgentHook> {
        let agent = &description.id;
        let remembered = self.remembered_hook(agent);
        let seen = self.seen();
        let has_run = seen.running.contains(agent);
        let is_known = has_run || !remembered.login_folders.is_empty();
        let is_on_this_computer = is_known || self.default_folder(agent).is_some();
        is_on_this_computer.then(|| AgentHook {
            agent: agent.clone(),
            name: description.name.clone(),
            state: self.state_of(agent, &remembered),
            asks_for_approval: self
                .catalogue
                .hook_rules(agent)
                .is_some_and(|rules| rules.asks_for_approval),
            has_run,
            problem: seen.problems.get(agent).cloned(),
        })
    }

    fn state_of(&self, agent: &AgentId, remembered: &RememberedHook) -> HookState {
        if self.catalogue.hook_rules(agent).is_none() {
            let rules = self.catalogue.resume_rules(agent);
            return match rules.is_some_and(|rules| rules.keeps_own_records) {
                true => HookState::NotNeeded,
                false => HookState::NotOffered,
            };
        }
        match remembered.answer {
            Some(HookAnswer::Added) => HookState::Added,
            Some(HookAnswer::Declined) => HookState::Declined,
            None => HookState::NotAnswered,
        }
    }

    fn remembered(&self) -> MutexGuard<'_, RememberedStateFile> {
        self.places
            .remembered
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn seen(&self) -> MutexGuard<'_, SeenAgents> {
        self.seen.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Clone, Copy)]
struct HookOrder<'order> {
    agent: &'order AgentId,
    change: HookChange,
}
