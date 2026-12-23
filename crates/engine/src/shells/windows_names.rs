use std::collections::BTreeMap;
use std::env;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::cmd::BUILT_IN_COMMANDS;
use super::names::ShellNames;
use super::posix_paths::posix_path;

const PATH_VARIABLE: &str = "PATH";
const MODULE_PATH_VARIABLE: &str = "PSModulePath";
const WINDOWS_PATH_SEPARATOR: char = ';';
const FISH_PATH_SEPARATOR: &str = ":";

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq)]
pub struct WindowsNames {
    pub commands: Vec<String>,
    pub variables: BTreeMap<String, String>,
}

impl WindowsNames {
    pub fn of_cmd(variables: BTreeMap<String, String>, aliases: Vec<String>) -> Self {
        let built_in = BUILT_IN_COMMANDS.iter().map(ToString::to_string);
        Self {
            commands: built_in.chain(aliases).collect(),
            variables,
        }
    }

    pub fn with_commands(self, more_commands: &[String]) -> Self {
        Self {
            commands: [&self.commands, more_commands].concat(),
            ..self
        }
    }

    pub fn program_folders(&self) -> Vec<PathBuf> {
        let own_path = || env::var(PATH_VARIABLE).unwrap_or_default();
        let path = self
            .variable(PATH_VARIABLE)
            .map_or_else(own_path, Into::into);
        env::split_paths(&path).collect()
    }

    pub fn module_path(&self) -> Option<&str> {
        self.variable(MODULE_PATH_VARIABLE)
    }

    fn variable(&self, wanted: &str) -> Option<&str> {
        self.variables
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(wanted))
            .map(|(_, value)| value.as_str())
    }

    pub fn into_shell_names(self) -> ShellNames {
        let mut names = ShellNames::default();
        for command in &self.commands {
            names.add_command(command);
        }
        for (name, value) in &self.variables {
            add_variable(&mut names, name, value);
        }
        names
    }
}

fn add_variable(names: &mut ShellNames, name: &str, value: &str) {
    if name.eq_ignore_ascii_case(PATH_VARIABLE) {
        names.add_variable(PATH_VARIABLE, &path_list_for_fish(value));
        return;
    }
    names.add_variable(name, value);
}

fn path_list_for_fish(folders: &str) -> String {
    folders
        .split(WINDOWS_PATH_SEPARATOR)
        .filter(|folder| !folder.is_empty())
        .map(|folder| posix_path(Path::new(folder)))
        .collect::<Vec<_>>()
        .join(FISH_PATH_SEPARATOR)
}
