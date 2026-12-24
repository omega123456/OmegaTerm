use std::fs;
use std::io;
use std::path::Path;
use std::sync::Arc;

use serde::Deserialize;
use thiserror::Error;

use super::command_line::{self, LaunchedCode};
use super::programs::RunningProgram;
use crate::contract::agents::{AgentDescription, AgentId};

const CATALOGUE_FILE_NAME: &str = "catalogue.toml";
const PYTHON_PACKAGES_FOLDER: &str = "site-packages";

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
}

#[derive(Debug)]
struct CataloguedAgent {
    description: Arc<AgentDescription>,
    programs: Vec<String>,
    programs_before_version: Vec<String>,
    packages: Vec<String>,
    python_modules: Vec<String>,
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
