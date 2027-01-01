use std::path::Path;
use std::time::Duration;

use super::typed_start::TypedStart;
use super::{FoundCompletions, MOST_COMPLETIONS, plain_completion};
use crate::contract::snapshot::Completion;
use crate::git::GitCall;

const GIT: &str = "git";
const DETAIL_SEPARATOR: char = '|';
const OPTION_START: char = '-';
const COMMAND_SEPARATORS: [char; 5] = ['|', ';', '&', '(', '{'];
const COMMANDS_TAKING_BRANCHES: [&str; 11] = [
    "branch",
    "checkout",
    "cherry-pick",
    "diff",
    "log",
    "merge",
    "push",
    "rebase",
    "reset",
    "show",
    "switch",
];
const LIST_OF_BRANCHES: [&str; 5] = [
    "for-each-ref",
    "--format=%(refname:short)",
    "refs/heads",
    "refs/remotes",
    "refs/tags",
];
const LONGEST_WAIT: Duration = Duration::from_secs(5);

pub struct GitCompletions<'file> {
    commands: Vec<GitCommand<'file>>,
}

struct GitCommand<'file> {
    name: &'file str,
    description: &'file str,
    options: Vec<&'file str>,
}

impl<'file> GitCompletions<'file> {
    pub fn from_list(list: &'file str) -> Self {
        Self {
            commands: list.lines().filter_map(git_command).collect(),
        }
    }

    pub fn complete(&self, before_cursor: &str, folder: &Path) -> Option<FoundCompletions> {
        self.complete_with(before_cursor, &|subcommand| {
            branches_for(subcommand, folder)
        })
    }

    pub fn complete_without_branches(&self, before_cursor: &str) -> Option<FoundCompletions> {
        self.complete_with(before_cursor, &|_| Vec::new())
    }

    fn complete_with(
        &self,
        before_cursor: &str,
        branches: &dyn Fn(&str) -> Vec<Completion>,
    ) -> Option<FoundCompletions> {
        let command = before_cursor
            .rsplit(COMMAND_SEPARATORS)
            .next()?
            .trim_start();
        let is_git = command
            .strip_prefix(GIT)
            .is_some_and(|rest| rest.starts_with(' '));
        if !is_git {
            return None;
        }
        let typed = command.rsplit(' ').next()?;
        let subcommand = command[..command.len() - typed.len()]
            .split_whitespace()
            .nth(1);
        let candidates = match subcommand {
            None => self.command_names(),
            Some(subcommand) if typed.starts_with(OPTION_START) => self.options_of(subcommand),
            Some(subcommand) => branches(subcommand),
        };
        let mut items =
            TypedStart::new(typed).best_matches(candidates, |candidate| &candidate.text);
        items.truncate(MOST_COMPLETIONS);
        if items.is_empty() {
            return None;
        }
        let length = typed.chars().count();
        Some(FoundCompletions {
            start: before_cursor.chars().count() - length,
            length,
            items,
        })
    }
}

impl GitCompletions<'_> {
    fn command_names(&self) -> Vec<Completion> {
        self.commands.iter().map(GitCommand::completion).collect()
    }

    fn options_of(&self, name: &str) -> Vec<Completion> {
        self.commands
            .iter()
            .filter(|command| command.name == name)
            .flat_map(|command| &command.options)
            .map(|option| plain_completion(*option))
            .collect()
    }
}

impl GitCommand<'_> {
    fn completion(&self) -> Completion {
        Completion {
            text: self.name.into(),
            description: Some(self.description.into()),
        }
    }
}

fn git_command(line: &str) -> Option<GitCommand<'_>> {
    let mut details = line.split(DETAIL_SEPARATOR).map(str::trim);
    Some(GitCommand {
        name: details.next()?,
        description: details.next()?,
        options: details
            .next()
            .unwrap_or_default()
            .split_whitespace()
            .collect(),
    })
}

fn branches_for(subcommand: &str, folder: &Path) -> Vec<Completion> {
    if !COMMANDS_TAKING_BRANCHES.contains(&subcommand) {
        return Vec::new();
    }
    branches(folder)
}

fn branches(folder: &Path) -> Vec<Completion> {
    let call = GitCall {
        folder,
        arguments: &LIST_OF_BRANCHES,
        patience: LONGEST_WAIT,
    };
    let names = call.output().unwrap_or_default();
    names.lines().map(plain_completion).collect()
}
