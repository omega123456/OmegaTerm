use std::collections::BTreeSet;

use toml_edit::{Array, Item, Value};

use crate::contract::prompt::{FolderStyle, PromptLines, PromptPart, PromptSymbol};
use crate::contract::settings::{
    AlertSound, CursorShape, LookSettings, NewAgents, NumberLimits, OptionKey, RightClick, TabRows,
    ThemeName, UpdateChecks,
};
use crate::contract::shells::{Platform, ShellId};
use crate::contract::worktrees::WorktreeFolder;

use super::unreadable_lines::is_stand_in;

#[derive(Clone, Debug, PartialEq)]
pub enum AcceptedValues {
    Switch,
    Text,
    Choice(Vec<&'static str>),
    Shell(Platform),
    Number(NumberLimits),
    WholeNumber(NumberLimits),
    Steps(&'static [u16]),
    Count,
    NamesOnce(Vec<&'static str>),
    Symbol,
    WorktreeFolder,
}

macro_rules! all_names_of {
    ($Choice:ident) => {
        $Choice::ALL.iter().map(|choice| choice.name()).collect()
    };
}

macro_rules! names_of {
    ($Choice:ident) => {
        AcceptedValues::Choice(all_names_of!($Choice))
    };
}

impl AcceptedValues {
    pub fn of_setting(name: &str) -> Self {
        match name {
            "theme" => names_of!(ThemeName),
            "cursor" => names_of!(CursorShape),
            "tab_rows" => names_of!(TabRows),
            "update_checks" => names_of!(UpdateChecks),
            "new_agents" => names_of!(NewAgents),
            "option_key" => names_of!(OptionKey),
            "right_click" => names_of!(RightClick),
            "sound" => names_of!(AlertSound),
            "commands_from_seconds" => Self::WholeNumber(NumberLimits::COMMAND_ALERTS_FROM_SECONDS),
            "shell_mac" => Self::Shell(Platform::Mac),
            "shell_windows" => Self::Shell(Platform::Windows),
            "font_family" => Self::Text,
            "font_size" => Self::Number(NumberLimits::FONT_SIZE),
            "line_height" => Self::Number(NumberLimits::LINE_HEIGHT),
            "opacity" => Self::WholeNumber(NumberLimits::OPACITY),
            "pane_padding" => Self::WholeNumber(NumberLimits::PANE_PADDING),
            "app_zoom" => Self::Steps(&LookSettings::APP_ZOOM_STEPS),
            "worktree_folder" => Self::WorktreeFolder,
            "scrollback_lines" => Self::Count,
            "parts" | "hidden" => Self::NamesOnce(all_names_of!(PromptPart)),
            "lines" => names_of!(PromptLines),
            "symbol" => Self::Symbol,
            "folder" => names_of!(FolderStyle),
            "time_from_seconds" => Self::WholeNumber(NumberLimits::PROMPT_TIME_FROM_SECONDS),
            _ => Self::Switch,
        }
    }

    pub fn accept(&self, item: &Item) -> Option<Value> {
        match self {
            Self::Switch => item.as_bool().map(Value::from),
            Self::Text => accepted_text(item, |text| !text.trim().is_empty()),
            Self::Choice(names) => accepted_text(item, |text| names.contains(&text)),
            Self::Shell(platform) => accepted_text(item, |text| is_shell_on(*platform, text)),
            Self::Number(limits) => number_in(item)
                .filter(|number| limits.allows(*number))
                .map(Value::from),
            Self::WholeNumber(limits) => item
                .as_integer()
                .filter(|_| number_in(item).is_some_and(|number| limits.allows(number)))
                .map(Value::from),
            Self::Steps(steps) => steps
                .iter()
                .find(|step| item.as_integer() == Some(i64::from(**step)))
                .map(|step| Value::from(i64::from(*step))),
            Self::Count => item
                .as_integer()
                .filter(|count| !count.is_negative())
                .map(Value::from),
            Self::NamesOnce(known_names) => names_used_once(item, known_names),
            Self::Symbol => accepted_text(item, is_symbol),
            Self::WorktreeFolder => accepted_text(item, is_worktree_folder),
        }
    }

    pub fn nearest(&self, item: &Item) -> Option<Value> {
        let Self::Steps(steps) = self else {
            return None;
        };
        let wanted = number_in(item)?;
        let is_between_steps =
            (f64::from(*steps.first()?)..=f64::from(*steps.last()?)).contains(&wanted);
        is_between_steps.then(|| Value::from(i64::from(nearest_step(wanted, steps))))
    }

    pub fn description(&self) -> String {
        match self {
            Self::Switch => "true or false".into(),
            Self::Text => "a name in quotes".into(),
            Self::Choice(names) => names.join(", "),
            Self::Shell(Platform::Mac) => "zsh, bash, fish".into(),
            Self::Shell(Platform::Windows) => {
                "powershell, pwsh, cmd, git_bash, or wsl: followed by a distribution".into()
            }
            Self::Number(limits) => {
                format!("a number from {} to {}", limits.minimum, limits.maximum)
            }
            Self::WholeNumber(limits) => format!(
                "a whole number from {} to {}",
                limits.minimum, limits.maximum
            ),
            Self::Steps(steps) => steps
                .iter()
                .map(u16::to_string)
                .collect::<Vec<_>>()
                .join(", "),
            Self::Count => "a whole number, 0 or more".into(),
            Self::NamesOnce(names) => {
                format!(
                    "a list with each of these once at most: {}",
                    names.join(", ")
                )
            }
            Self::Symbol => format!(
                "up to {} characters in quotes, without control characters",
                PromptSymbol::MOST_CHARACTERS
            ),
            Self::WorktreeFolder => {
                format!("a folder in quotes, such as {}", WorktreeFolder::default())
            }
        }
    }
}

pub fn nearest_step(wanted: f64, steps: &[u16]) -> u16 {
    let distance = |step: u16| (f64::from(step) - wanted).abs();
    steps
        .iter()
        .copied()
        .min_by(|left, right| distance(*left).total_cmp(&distance(*right)))
        .unwrap_or_default()
}

fn accepted_text(item: &Item, is_accepted: impl Fn(&str) -> bool) -> Option<Value> {
    item.as_str()
        .filter(|text| !is_stand_in(text) && is_accepted(text))
        .map(Value::from)
}

fn names_used_once(item: &Item, known_names: &[&str]) -> Option<Value> {
    let entries = item.as_array()?;
    let names: Vec<&str> = entries
        .iter()
        .filter_map(Value::as_str)
        .filter(|name| known_names.contains(name))
        .collect();
    let different_names: BTreeSet<&str> = names.iter().copied().collect();
    let is_every_entry_accepted = different_names.len() == entries.len();
    is_every_entry_accepted.then(|| Array::from_iter(names).into())
}

fn is_symbol(text: &str) -> bool {
    PromptSymbol::try_from(text.to_owned()).is_ok()
}

fn is_worktree_folder(text: &str) -> bool {
    WorktreeFolder::try_from(text.to_owned()).is_ok()
}

fn is_shell_on(platform: Platform, name: &str) -> bool {
    ShellId::try_from(name.to_owned()).is_ok_and(|shell| shell.platform() == platform)
}

fn number_in(item: &Item) -> Option<f64> {
    let whole_number = item
        .as_integer()
        .and_then(|number| i32::try_from(number).ok())
        .map(f64::from);
    item.as_float().or(whole_number)
}
