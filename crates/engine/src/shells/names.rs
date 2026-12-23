use std::collections::{BTreeMap, BTreeSet};

use crate::terminal::messages::Message;

const RECORD_END: char = '\0';
const COMMAND_RECORD: char = 'n';
const VARIABLE_RECORD: char = 'v';
const VALUE_SEPARATOR: char = '=';
const FIRST_PART: usize = 1;
const LAST_PART: &str = "last";
const OWN_PREFIX: &str = "omegaterm_";
const FISH_PREFIXES: [&str; 3] = ["fish_", "__fish", "OMEGATERM_"];
const VARIABLES_OF_THE_COMMAND_LINE: [&str; 20] = [
    "BASH_SILENCE_DEPRECATION_WARNING",
    "COLORTERM",
    "COLUMNS",
    "FISH_VERSION",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "LINES",
    "OLDPWD",
    "PROMPT",
    "PWD",
    "SHLVL",
    "TERM",
    "XDG_CACHE_HOME",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
    "ZDOTDIR",
    "_",
    "history",
    "status",
];

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ShellNames {
    pub commands: BTreeSet<String>,
    pub variables: BTreeMap<String, String>,
}

impl ShellNames {
    pub fn from_records(records: &str) -> Self {
        let mut names = Self::default();
        for record in records.split(RECORD_END) {
            names.add_record(record);
        }
        names
    }

    fn add_record(&mut self, record: &str) {
        if let Some(command) = record.strip_prefix(COMMAND_RECORD) {
            self.add_command(command);
        }
        let variable = record
            .strip_prefix(VARIABLE_RECORD)
            .and_then(|variable| variable.split_once(VALUE_SEPARATOR));
        if let Some((name, value)) = variable {
            self.add_variable(name, value);
        }
    }

    pub fn add_command(&mut self, name: &str) {
        let is_ours = name.starts_with(OWN_PREFIX);
        if !is_ours && is_command_name(name) {
            self.commands.insert(name.into());
        }
    }

    pub fn leave_out_commands(&mut self, programs: &[String]) {
        let programs: BTreeSet<String> = programs
            .iter()
            .map(|program| program.to_lowercase())
            .collect();
        self.commands
            .retain(|command| !programs.contains(&command.to_lowercase()));
    }

    pub fn add_variable(&mut self, name: &str, value: &str) {
        if is_wanted_variable(name) {
            self.variables.insert(name.into(), value.into());
        }
    }

    pub fn step_towards(&self, wanted: &Self, most_new_commands: usize) -> Self {
        let kept = self.commands.intersection(&wanted.commands);
        let new = wanted.commands.difference(&self.commands);
        Self {
            commands: kept.chain(new.take(most_new_commands)).cloned().collect(),
            variables: wanted.variables.clone(),
        }
    }

    pub fn fish_script_after(&self, earlier: &Self) -> String {
        let removed_variables = earlier
            .variables
            .keys()
            .filter(|name| !self.variables.contains_key(*name))
            .map(|name| format!("set -e {name}\n"));
        let changed_variables = self
            .variables
            .iter()
            .filter(|(name, value)| earlier.variables.get(*name) != Some(*value))
            .map(|(name, value)| format!("set -gx {name} {}\n", quoted_for_fish(value)));
        let removed_commands = earlier
            .commands
            .difference(&self.commands)
            .map(|name| format!("omegaterm_remove_name {}\n", quoted_for_fish(name)));
        let new_commands: String = self
            .commands
            .difference(&earlier.commands)
            .map(|name| format!(" {}", quoted_for_fish(name)))
            .collect();
        let adding_commands =
            (!new_commands.is_empty()).then(|| format!("omegaterm_add_names{new_commands}\n"));
        removed_variables
            .chain(changed_variables)
            .chain(removed_commands)
            .chain(adding_commands)
            .collect()
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum NamesList {
    Commands,
    Programs,
}

impl NamesList {
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "commands" => Some(Self::Commands),
            "programs" => Some(Self::Programs),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NamesPart {
    pub list: NamesList,
    pub number: usize,
    pub is_last: bool,
    pub names: Vec<String>,
}

impl NamesPart {
    pub fn read(message: &Message) -> Option<Self> {
        let mut values = message.values().into_iter();
        Some(Self {
            list: NamesList::from_name(&values.next()?)?,
            number: values.next()?.parse().ok()?,
            is_last: values.next()? == LAST_PART,
            names: values.collect(),
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct NamesInParts {
    arriving: Vec<NamesPart>,
    complete: BTreeMap<NamesList, ShellNames>,
}

impl NamesInParts {
    pub fn add(&mut self, part: NamesPart) -> bool {
        if part.number == FIRST_PART {
            self.arriving.clear();
        }
        if !self.goes_on_with(&part) {
            self.arriving.clear();
            return false;
        }
        let list = part.list;
        let is_complete = part.is_last;
        self.arriving.push(part);
        if is_complete {
            let names = self.take_arrived();
            self.complete.insert(list, names);
        }
        is_complete
    }

    fn goes_on_with(&self, part: &NamesPart) -> bool {
        let is_next = part.number == self.arriving.len() + FIRST_PART;
        let is_same_list = self
            .arriving
            .iter()
            .all(|earlier| earlier.list == part.list);
        is_next && is_same_list
    }

    fn take_arrived(&mut self) -> ShellNames {
        let mut names = ShellNames::default();
        for name in self.arriving.drain(..).flat_map(|part| part.names) {
            names.add_command(&name);
        }
        names
    }

    pub fn all(&self) -> ShellNames {
        let commands = self.complete.values().flat_map(|names| &names.commands);
        ShellNames {
            commands: commands.cloned().collect(),
            variables: BTreeMap::new(),
        }
    }
}

fn is_command_name(name: &str) -> bool {
    let is_readable = !name.is_empty() && !name.contains(|character: char| character.is_control());
    let is_option_or_path = name.starts_with('-') || name.contains('/');
    is_readable && !is_option_or_path
}

fn is_wanted_variable(name: &str) -> bool {
    let is_for_fish = FISH_PREFIXES.iter().any(|prefix| name.starts_with(prefix));
    let is_kept_apart = VARIABLES_OF_THE_COMMAND_LINE.contains(&name);
    is_variable_name(name) && !is_for_fish && !is_kept_apart
}

fn is_variable_name(name: &str) -> bool {
    let is_name_character = |character: char| character.is_ascii_alphanumeric() || character == '_';
    !name.is_empty() && name.chars().all(is_name_character)
}

pub fn quoted_for_fish(text: &str) -> String {
    format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'"))
}

pub fn quoted_for_posix(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}
