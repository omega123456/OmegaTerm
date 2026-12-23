use std::path::Path;
use std::process::Command;

use super::{FoundCompletions, MOST_COMPLETIONS, plain_completion};
use crate::contract::snapshot::Completion;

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
const BRANCH_KINDS: [&str; 3] = ["refs/heads", "refs/remotes", "refs/tags"];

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
        let items: Vec<_> = candidates
            .into_iter()
            .filter(|candidate| candidate.text.starts_with(typed))
            .take(MOST_COMPLETIONS)
            .collect();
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
    let mut git = Command::new(GIT);
    git.arg("-C")
        .arg(folder)
        .args(["for-each-ref", "--format=%(refname:short)"])
        .args(BRANCH_KINDS);
    hide_window(&mut git);
    let Ok(answer) = git.output() else {
        return Vec::new();
    };
    String::from_utf8_lossy(&answer.stdout)
        .lines()
        .map(plain_completion)
        .collect()
}

#[cfg(windows)]
fn hide_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;

    use windows::Win32::System::Threading::CREATE_NO_WINDOW;

    command.creation_flags(CREATE_NO_WINDOW.0);
}

#[cfg(unix)]
const fn hide_window(_command: &mut Command) {}
