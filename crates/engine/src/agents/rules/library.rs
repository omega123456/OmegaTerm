use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use log::warn;

use super::rule_file::RuleFile;
use super::rule_set::RuleSet;
use crate::agents::catalogue::Catalogue;
use crate::contract::agents::AgentId;
use crate::folders::{BundledFolders, PersonalFolders};

const BUILT_IN_RULES_FOLDER: &str = "rules";
const RULE_FILE_EXTENSION: &str = "toml";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuleFolders {
    pub built_in: PathBuf,
    pub downloaded: PathBuf,
    pub own: PathBuf,
}

impl RuleFolders {
    pub fn new(bundled: &BundledFolders, personal: &PersonalFolders) -> Self {
        Self {
            built_in: bundled.agents().join(BUILT_IN_RULES_FOLDER),
            downloaded: personal.downloaded_agent_rules(),
            own: personal.own_agent_rules(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RuleProblem {
    pub file: String,
    pub reason: String,
}

#[derive(Debug, Default)]
pub struct RuleLibrary {
    rules_by_agent: HashMap<AgentId, Arc<RuleSet>>,
    problems: Vec<RuleProblem>,
}

impl RuleLibrary {
    pub fn load(catalogue: &Catalogue, folders: &RuleFolders) -> Self {
        let mut own = LoadedFiles::from_folder(&folders.own);
        let mut downloaded = LoadedFiles::from_folder(&folders.downloaded);
        let mut built_in = LoadedFiles::from_folder(&folders.built_in);
        let rules_by_agent = catalogue
            .descriptions()
            .filter_map(|description| {
                let agent = &description.id;
                let own_file = own.take(agent);
                let published_file = newer(built_in.take(agent), downloaded.take(agent));
                let chosen_file = own_file.or(published_file)?;
                Some((agent.clone(), Arc::new(chosen_file.into_rules())))
            })
            .collect();
        own.report_unused_files();
        Self {
            rules_by_agent,
            problems: [own.problems, downloaded.problems, built_in.problems].concat(),
        }
    }

    pub fn rules_for(&self, agent: &AgentId) -> Option<&Arc<RuleSet>> {
        self.rules_by_agent.get(agent)
    }

    pub fn problems(&self) -> &[RuleProblem] {
        &self.problems
    }
}

fn newer(built_in: Option<RuleFile>, downloaded: Option<RuleFile>) -> Option<RuleFile> {
    let built_in_version = built_in.as_ref().map(RuleFile::version);
    let is_download_newer = downloaded.as_ref().map(RuleFile::version) > built_in_version;
    if is_download_newer {
        return downloaded;
    }
    built_in
}

#[derive(Default)]
struct LoadedFiles {
    files: Vec<RuleFile>,
    problems: Vec<RuleProblem>,
}

impl LoadedFiles {
    fn from_folder(folder: &Path) -> Self {
        let mut loaded = Self::default();
        for path in rule_files_in(folder) {
            loaded.add(&path);
        }
        loaded
    }

    fn add(&mut self, path: &Path) {
        match read_rule_file(path) {
            Ok(file) => self.files.push(file),
            Err(reason) => self.report(path, reason),
        }
    }

    fn report(&mut self, path: &Path, reason: String) {
        warn!("skipped the agent rules in {}: {reason}", path.display());
        self.problems.push(RuleProblem {
            file: path.display().to_string(),
            reason,
        });
    }

    fn take(&mut self, agent: &AgentId) -> Option<RuleFile> {
        let position = self.files.iter().position(|file| file.is_for(agent))?;
        Some(self.files.remove(position))
    }

    fn report_unused_files(&mut self) {
        for file in std::mem::take(&mut self.files) {
            let agent = &file.id().0;
            warn!("no agent uses the own rules for \"{agent}\"");
            self.problems.push(RuleProblem {
                file: agent.clone(),
                reason: "There is no such agent, or another file already has its rules".into(),
            });
        }
    }
}

fn rule_files_in(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension() == Some(RULE_FILE_EXTENSION.as_ref()))
        .collect();
    files.sort();
    files
}

fn read_rule_file(path: &Path) -> Result<RuleFile, String> {
    let text = fs::read_to_string(path).map_err(|error| error.to_string())?;
    RuleFile::parse(&text).map_err(|error| error.to_string())
}
