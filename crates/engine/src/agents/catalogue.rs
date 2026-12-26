use std::fs;
use std::io;
use std::path::Path;
use std::sync::Arc;

use serde::Deserialize;
use thiserror::Error;

use super::background::rules::BackgroundRules;
use super::command_in_login::CommandInLogin;
use super::command_line::{self, LaunchedCode};
use super::command_words::CommandSyntax;
use super::conversations::is_usable;
use super::hooks::rules::HookRules;
use super::launcher::{Launcher, LauncherSearch, TypedCommand};
use super::programs::RunningProgram;
use super::resume_rules::ResumeRules;
use crate::contract::agents::{AgentDescription, AgentId};
use crate::contract::layout::PaneAgent;
use crate::contract::shells::ShellId;

const CATALOGUE_FILE_NAME: &str = "catalogue.toml";
const PYTHON_PACKAGES_FOLDER: &str = "site-packages";
const NODE_PACKAGES_PREFIX: &str = "node_modules/";
const PACKAGE_VERSION_MARK: char = '@';

#[derive(Debug, Error)]
pub enum CatalogueError {
    #[error("the agent catalogue could not be opened: {0}")]
    NotOpened(#[from] io::Error),
    #[error("the agent catalogue contains a mistake: {0}")]
    Unreadable(#[from] toml_edit::de::Error),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CatalogueFile {
    agents: Vec<CatalogueFileEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CatalogueFileEntry {
    id: AgentId,
    name: String,
    mark: String,
    programs: Vec<String>,
    #[serde(default)]
    programs_before_version: Vec<String>,
    #[serde(default)]
    packages: Vec<String>,
    #[serde(default)]
    python_modules: Vec<String>,
    #[serde(default)]
    pastes_images_with_alt_v_on_windows: bool,
    #[serde(default)]
    resume: Option<ResumeRules>,
    #[serde(default)]
    background: Option<BackgroundRules>,
}

#[derive(Debug)]
struct CataloguedAgent {
    description: Arc<AgentDescription>,
    programs: Vec<String>,
    programs_before_version: Vec<String>,
    packages: Vec<String>,
    python_modules: Vec<String>,
    resume: Option<ResumeRules>,
    background: Option<BackgroundRules>,
}

impl From<CatalogueFileEntry> for CataloguedAgent {
    fn from(entry: CatalogueFileEntry) -> Self {
        Self {
            description: Arc::new(AgentDescription {
                id: entry.id,
                name: entry.name,
                mark: entry.mark,
                pastes_images_with_alt_v_on_windows: entry.pastes_images_with_alt_v_on_windows,
            }),
            programs: entry.programs,
            programs_before_version: entry.programs_before_version,
            packages: entry.packages,
            python_modules: entry.python_modules,
            resume: entry.resume,
            background: entry.background,
        }
    }
}

impl CataloguedAgent {
    fn has_program_called(&self, name: &str) -> bool {
        let is_listed = self.programs.iter().any(|program| program == name);
        is_listed || self.has_versioned_program_called(name)
    }

    fn has_versioned_program_called(&self, name: &str) -> bool {
        self.programs_before_version
            .iter()
            .filter_map(|beginning| name.strip_prefix(beginning.as_str()))
            .any(|version| version.starts_with(|character: char| character.is_ascii_digit()))
    }

    fn is_named_by(&self, word: &str) -> bool {
        self.has_program_called(&command_line::program_name(word)) || self.has_package_called(word)
    }

    fn has_package_called(&self, word: &str) -> bool {
        let without_version = word
            .rsplit_once(PACKAGE_VERSION_MARK)
            .map(|(package, _)| package)
            .filter(|package| !package.is_empty())
            .unwrap_or(word);
        self.packages
            .iter()
            .filter_map(|package| package.strip_prefix(NODE_PACKAGES_PREFIX))
            .any(|package| package == without_version)
    }

    fn is_launched_by(&self, code: LaunchedCode<'_>) -> bool {
        match code {
            LaunchedCode::Script(path) => self.owns_script(path),
            LaunchedCode::PythonModule(module) => self.owns_python_module(module),
            LaunchedCode::PythonText(text) => self.is_imported_in(text),
        }
    }

    fn owns_script(&self, path: &str) -> bool {
        self.has_program_called(&command_line::program_name(path))
            || self
                .packages
                .iter()
                .any(|package| command_line::is_inside_folder(path, package))
            || self
                .python_modules
                .iter()
                .map(|module| format!("{PYTHON_PACKAGES_FOLDER}/{module}"))
                .any(|package| command_line::is_inside_folder(path, &package))
    }

    fn owns_python_module(&self, launched: &str) -> bool {
        let outermost = launched.split('.').next().unwrap_or_default();
        self.python_modules.iter().any(|module| module == outermost)
    }

    fn is_imported_in(&self, text: &str) -> bool {
        self.python_modules
            .iter()
            .any(|module| text.contains(&format!("from {module}.")))
    }
}

#[derive(Debug)]
pub struct Catalogue {
    agents: Vec<CataloguedAgent>,
}

impl Catalogue {
    pub fn load(agents_folder: &Path) -> Result<Self, CatalogueError> {
        let text = fs::read_to_string(agents_folder.join(CATALOGUE_FILE_NAME))?;
        Ok(Self::from_text(&text)?)
    }

    pub fn from_text(text: &str) -> Result<Self, toml_edit::de::Error> {
        let file: CatalogueFile = toml_edit::de::from_str(text)?;
        Ok(Self {
            agents: file.agents.into_iter().map(CataloguedAgent::from).collect(),
        })
    }

    pub fn descriptions(&self) -> impl Iterator<Item = &Arc<AgentDescription>> {
        self.agents.iter().map(|agent| &agent.description)
    }

    fn agent(&self, id: &AgentId) -> Option<&CataloguedAgent> {
        self.agents.iter().find(|agent| agent.description.id == *id)
    }

    pub fn resume_rules(&self, id: &AgentId) -> Option<&ResumeRules> {
        self.agent(id)?.resume.as_ref()
    }

    pub fn hook_rules(&self, id: &AgentId) -> Option<&HookRules> {
        self.resume_rules(id)?.hook.as_ref()
    }

    pub fn background_rules(&self, id: &AgentId) -> Option<&BackgroundRules> {
        self.agent(id)?.background.as_ref()
    }

    pub fn program_to_resume(&self, id: &AgentId) -> Option<String> {
        let agent = self.agent(id)?;
        let own_choice = agent.resume.as_ref()?.program.clone();
        own_choice.or_else(|| agent.programs.first().cloned())
    }

    pub fn launcher_in(&self, id: &AgentId, typed: TypedCommand<'_>) -> Launcher {
        let agent = self.agent(id);
        let Some((agent, rules)) = agent.and_then(|agent| Some((agent, agent.resume.as_ref()?)))
        else {
            return Launcher::NotRemembered;
        };
        let search = LauncherSearch {
            names_agent: &|word| agent.is_named_by(word),
            rules,
        };
        search.launcher_in(typed)
    }

    pub fn command_to_resume(&self, agent: &PaneAgent) -> Option<String> {
        let rules = self.resume_rules(&agent.agent)?;
        let arguments = agent
            .conversation
            .as_ref()
            .filter(|conversation| is_usable(conversation))
            .map(|conversation| rules.arguments_for(conversation));
        Some(
            [Some(agent.launcher.clone()), arguments]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" "),
        )
    }

    pub fn command_to_start(&self, agent: &PaneAgent, shell: &ShellId) -> Option<String> {
        if agent.background_session.is_some() {
            return self.command_to_attach(agent, shell);
        }
        let command = self.command_to_resume(agent)?;
        if agent.login_folder.is_none() {
            return Some(command);
        }
        self.command_in_login_of(agent, &command)?
            .written_for(CommandSyntax::of(shell))
    }

    fn command_to_attach(&self, agent: &PaneAgent, shell: &ShellId) -> Option<String> {
        let session = agent.background_session.as_deref();
        let session = session.filter(|session| is_usable(session))?;
        let rules = self.background_rules(&agent.agent)?;
        let command = format!("{} {}", agent.launcher, rules.arguments_to_attach(session));
        self.command_in_login_of(agent, &command)?
            .written_for(CommandSyntax::of(shell))
    }

    fn command_in_login_of<'command>(
        &'command self,
        agent: &'command PaneAgent,
        command: &'command str,
    ) -> Option<CommandInLogin<'command>> {
        Some(CommandInLogin {
            command,
            variable: self.resume_rules(&agent.agent)?.login.folder_variable()?,
            folder: agent.login_folder.as_deref(),
        })
    }

    pub fn contains(&self, id: &AgentId) -> bool {
        self.descriptions().any(|description| description.id == *id)
    }

    pub fn agent_running_as(&self, program: &RunningProgram) -> Option<Arc<AgentDescription>> {
        let names = command_line::names_of(program);
        let named = names.iter().find_map(|name| self.agent_called(name));
        named.or_else(|| self.agent_launched_by(program))
    }

    fn agent_called(&self, name: &str) -> Option<Arc<AgentDescription>> {
        self.first_agent(|agent| agent.has_program_called(name))
    }

    fn agent_launched_by(&self, program: &RunningProgram) -> Option<Arc<AgentDescription>> {
        let code = command_line::code_launched_by(program)?;
        self.first_agent(|agent| agent.is_launched_by(code))
    }

    fn first_agent(
        &self,
        is_wanted: impl Fn(&CataloguedAgent) -> bool,
    ) -> Option<Arc<AgentDescription>> {
        self.agents
            .iter()
            .find(|agent| is_wanted(agent))
            .map(|agent| Arc::clone(&agent.description))
    }
}
