use super::command_words::{CommandPart, CommandSyntax, Word, parts_of};
use super::resume_rules::ResumeRules;
use super::secrets::{holds_secret_value, is_secret_name};

const END_OF_OPTIONS: &str = "--";
const OPTION_PREFIX: char = '-';
const VALUE_SEPARATOR: char = '=';
const PREPARING_COMMANDS: [&str; 8] = [
    "cd",
    "source",
    ".",
    "export",
    "set",
    "pushd",
    "set-location",
    "setenv",
];
const COMMANDS_THAT_SET_VARIABLES: [&str; 3] = ["export", "set", "setenv"];
const POWERSHELL_VARIABLE_PREFIX: &str = "$env:";
const PROGRAMS_THAT_START_OTHERS: [&str; 36] = [
    "bash",
    "bun",
    "bunx",
    "caffeinate",
    "cmd",
    "command",
    "deno",
    "direnv",
    "doas",
    "env",
    "exec",
    "fish",
    "just",
    "make",
    "mise",
    "nice",
    "nix",
    "node",
    "nohup",
    "npm",
    "npx",
    "pnpm",
    "powershell",
    "pwsh",
    "python",
    "python3",
    "sh",
    "ssh",
    "su",
    "sudo",
    "time",
    "tmux",
    "uv",
    "uvx",
    "yarn",
    "zsh",
];

#[derive(Clone, Copy, Debug)]
pub struct TypedCommand<'text> {
    pub text: &'text str,
    pub syntax: CommandSyntax,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Launcher {
    Command(String),
    Unclear,
    NotRemembered,
}

pub(super) struct LauncherSearch<'rules> {
    pub names_agent: &'rules dyn Fn(&str) -> bool,
    pub rules: &'rules ResumeRules,
}

impl LauncherSearch<'_> {
    pub fn launcher_in(&self, typed: TypedCommand<'_>) -> Launcher {
        let is_kept_private = typed.text.starts_with(char::is_whitespace);
        if is_kept_private {
            return Launcher::NotRemembered;
        }
        let Some(mut parts) = parts_of(typed.text, typed.syntax) else {
            return self.launcher_in_complex(typed.text);
        };
        let Some(last) = parts.pop() else {
            return Launcher::Unclear;
        };
        let holds_a_secret = parts.iter().chain([&last]).any(has_secret);
        if holds_a_secret {
            return Launcher::NotRemembered;
        }
        let Some(launcher_length) = self.launcher_length(&last.words) else {
            return Launcher::Unclear;
        };
        let (launcher, rest) = last.words.split_at(launcher_length);
        if self.asks_for_one_answer(rest) {
            return Launcher::NotRemembered;
        }
        parts.retain(is_preparation);
        let start = CommandPart {
            words: launcher
                .iter()
                .chain(self.kept_options(rest))
                .cloned()
                .collect(),
            separator: last.separator,
        };
        remembered_without_secrets(&parts, &start)
    }

    fn launcher_in_complex(&self, text: &str) -> Launcher {
        let must_be_forgotten = text
            .split_whitespace()
            .any(|word| self.is_option_for_one_answer(word) || names_secret(word));
        if must_be_forgotten {
            return Launcher::NotRemembered;
        }
        Launcher::Unclear
    }

    fn launcher_length(&self, words: &[Word]) -> Option<usize> {
        let first = words.iter().position(|word| !is_assignment(word))?;
        if self.is_named_by(&words[first]) {
            return Some(first + 1);
        }
        let after_first = &words[first + 1..];
        let to_length = |position: usize| first + position + 2;
        if let Some(end_of_options) = end_of_wrapper_options(after_first) {
            let next = after_first.get(end_of_options + 1);
            let names_program = next.is_some_and(|word| self.is_named_by(word));
            return Some(to_length(end_of_options) + usize::from(names_program));
        }
        let starts_others =
            PROGRAMS_THAT_START_OTHERS.contains(&words[first].meaning.to_lowercase().as_str());
        if !starts_others {
            return Some(first + 1);
        }
        after_first
            .iter()
            .position(|word| self.is_named_by(word))
            .map(to_length)
    }

    fn is_named_by(&self, word: &Word) -> bool {
        (self.names_agent)(&word.meaning)
    }

    fn asks_for_one_answer(&self, rest: &[Word]) -> bool {
        let begins_with_a_task = rest
            .first()
            .is_some_and(|word| self.rules.asks_for_one_answer(&word.meaning));
        begins_with_a_task
            || before_end_of_options(rest).any(|word| self.is_option_for_one_answer(&word.meaning))
    }

    fn is_option_for_one_answer(&self, word: &str) -> bool {
        word.starts_with(OPTION_PREFIX) && self.rules.asks_for_one_answer(name_of_option(word))
    }

    fn kept_options<'words>(&self, rest: &'words [Word]) -> Vec<&'words Word> {
        let options = before_end_of_options(rest).count();
        let mut left = &rest[..options];
        let mut kept = Vec::new();
        while !left.is_empty() {
            let kept_at_start = self.kept_at_start(left);
            kept.extend(kept_at_start);
            left = &left[kept_at_start.len().max(1)..];
        }
        kept
    }

    fn kept_at_start<'words>(&self, words: &'words [Word]) -> &'words [Word] {
        let name = name_of_option(&words[0].meaning);
        let is_option = self.rules.keeps_option(name);
        let has_value_inside = is_option && words[0].meaning.contains(VALUE_SEPARATOR);
        if has_value_inside || self.rules.keeps_flag(name) {
            return &words[..1];
        }
        let is_value_next = words
            .get(1)
            .is_some_and(|value| !value.meaning.starts_with(OPTION_PREFIX));
        if is_option && is_value_next {
            return &words[..2];
        }
        &[]
    }
}

fn remembered_without_secrets(preparations: &[CommandPart], start: &CommandPart) -> Launcher {
    let holds_a_secret = preparations
        .iter()
        .chain([start])
        .flat_map(|part| &part.words)
        .any(|word| holds_secret_value(&word.meaning));
    if holds_a_secret {
        return Launcher::NotRemembered;
    }
    let preparation: String = preparations
        .iter()
        .map(|part| format!("{} {} ", part.written(), part.separator))
        .collect();
    Launcher::Command(preparation + &start.written())
}

fn before_end_of_options(words: &[Word]) -> impl Iterator<Item = &Word> {
    words
        .iter()
        .take_while(|word| word.meaning != END_OF_OPTIONS)
}

fn end_of_wrapper_options(words: &[Word]) -> Option<usize> {
    let end = words
        .iter()
        .position(|word| word.meaning == END_OF_OPTIONS)?;
    let has_own_command = words[..end]
        .iter()
        .any(|word| !word.meaning.starts_with(OPTION_PREFIX));
    has_own_command.then_some(end)
}

fn name_of_option(word: &str) -> &str {
    word.split(VALUE_SEPARATOR).next().unwrap_or(word)
}

fn is_assignment(word: &Word) -> bool {
    let name = word
        .meaning
        .split_once(VALUE_SEPARATOR)
        .map(|(name, _)| name);
    name.is_some_and(|name| {
        let begins_like_a_name =
            name.starts_with(|first: char| first.is_alphabetic() || first == '_');
        begins_like_a_name && name.chars().all(is_part_of_a_name)
    })
}

const fn is_part_of_a_name(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

fn command_of(part: &CommandPart) -> String {
    part.words
        .first()
        .map(|word| word.meaning.to_lowercase())
        .unwrap_or_default()
}

fn is_preparation(part: &CommandPart) -> bool {
    let first = command_of(part);
    PREPARING_COMMANDS.contains(&first.as_str())
        || first.starts_with(POWERSHELL_VARIABLE_PREFIX)
        || part.words.iter().all(is_assignment)
}

fn has_secret(part: &CommandPart) -> bool {
    let command = command_of(part);
    let sets_variables = COMMANDS_THAT_SET_VARIABLES.contains(&command.as_str())
        || command.starts_with(POWERSHELL_VARIABLE_PREFIX);
    part.words.iter().any(|word| {
        names_secret(&word.meaning) || (sets_variables && is_secret_name(&word.meaning))
    })
}

fn names_secret(word: &str) -> bool {
    let sets_something = word.starts_with(OPTION_PREFIX) || word.contains(VALUE_SEPARATOR);
    let name = name_of_option(word);
    let is_one_name = !name.contains(char::is_whitespace);
    sets_something && is_one_name && is_secret_name(name)
}
