use std::collections::{BTreeSet, VecDeque};
use std::io;
use std::path::Path;
use std::time::Duration;

use portable_pty::CommandBuilder;

use super::adapter::{
    CompletionSource, ShellAdapter, ShellCommand, ShellSetup, TIME_FOR_A_WINDOWS_SHELL_TO_BEGIN,
};
use super::environment::shell_command;

const PROMPT_VARIABLE: &str = "PROMPT";
const PROMPT_MESSAGE: &str = "prompt";
const CONTINUES_ON_NEXT_LINE: char = '^';
const QUOTE: char = '"';
const OPENING: char = '(';
const CLOSING: char = ')';
const TAB: &str = "\t";
const FOUR_SPACES: &str = "    ";
const COMMAND_SEPARATORS: [char; 4] = ['&', '|', '(', '@'];
const WORDS_BEFORE_BLOCKS: [&str; 3] = ["do", "else", "in"];
const CONDITION_START: &str = "if ";
const ALIAS_PROGRAMS: [&str; 2] = ["doskey", "doskey.exe"];
const ALIAS_SEPARATOR: char = '=';
const OPTION_START: char = '/';
const COMMENT_STARTS: [&str; 2] = ["rem ", "::"];

pub const BUILT_IN_COMMANDS: [&str; 43] = [
    "assoc", "break", "call", "cd", "chdir", "cls", "color", "copy", "date", "del", "dir", "echo",
    "endlocal", "erase", "exit", "for", "ftype", "goto", "if", "md", "mkdir", "mklink", "move",
    "path", "pause", "popd", "prompt", "pushd", "rd", "rem", "ren", "rename", "rmdir", "set",
    "setlocal", "shift", "start", "time", "title", "type", "ver", "verify", "vol",
];

pub struct Cmd {
    setup: ShellSetup,
    waiting_commands: VecDeque<Vec<u8>>,
    aliases: BTreeSet<String>,
}

impl Cmd {
    pub const fn new(setup: ShellSetup) -> Self {
        Self {
            setup,
            waiting_commands: VecDeque::new(),
            aliases: BTreeSet::new(),
        }
    }
}

impl Cmd {
    fn note_alias(&mut self, command: &str) {
        let Some(alias) = AliasChange::in_command(command) else {
            return;
        };
        if alias.is_removed {
            self.aliases.remove(&alias.name);
            return;
        }
        self.aliases.insert(alias.name);
    }
}

struct AliasChange {
    name: String,
    is_removed: bool,
}

impl AliasChange {
    fn in_command(command: &str) -> Option<Self> {
        let (program, definition) = command.trim().split_once(char::is_whitespace)?;
        let sets_aliases = ALIAS_PROGRAMS
            .iter()
            .any(|alias_program| alias_program.eq_ignore_ascii_case(program));
        let (name, text) = definition.split_once(ALIAS_SEPARATOR)?;
        let name = name.trim();
        let has_options = name.contains(char::is_whitespace) || name.starts_with(OPTION_START);
        if !sets_aliases || has_options {
            return None;
        }
        Some(Self {
            name: name.into(),
            is_removed: text.trim().is_empty(),
        })
    }
}

impl ShellAdapter for Cmd {
    fn launch(&mut self) -> io::Result<CommandBuilder> {
        let mut command = shell_command(&self.setup);
        command.arg("/K");
        let secret = &self.setup.secret;
        command.env(
            PROMPT_VARIABLE,
            format!("$P$G$E]9278;{secret};{PROMPT_MESSAGE};$P\x07"),
        );
        Ok(command)
    }

    fn submit(&mut self, command: &ShellCommand) -> io::Result<Vec<u8>> {
        let commands = complete_commands(&command.text);
        for command in &commands {
            self.note_alias(command);
        }
        self.waiting_commands = commands.into_iter().map(|lines| typed(&lines)).collect();
        Ok(self.next_lines().unwrap_or_else(|| typed("")))
    }

    fn next_lines(&mut self) -> Option<Vec<u8>> {
        self.waiting_commands.pop_front()
    }

    fn has_waiting_lines(&self) -> bool {
        !self.waiting_commands.is_empty()
    }

    fn forget_waiting_lines(&mut self) {
        self.waiting_commands.clear();
    }

    fn change_folder(&self, folder: &Path) -> String {
        format!("cd /d \"{}\"", folder.display())
    }

    fn may_send(&self, kind: &str) -> bool {
        kind == PROMPT_MESSAGE
    }

    fn is_unfinished(&self, text: &str) -> bool {
        is_unfinished(text)
    }

    fn completions(&self) -> CompletionSource {
        CompletionSource::Files
    }

    fn aliases(&self) -> Vec<String> {
        self.aliases.iter().cloned().collect()
    }

    fn time_until_control_c_works(&self) -> Duration {
        TIME_FOR_A_WINDOWS_SHELL_TO_BEGIN
    }

    fn clear_screen_command(&self) -> Option<&'static str> {
        Some("cls")
    }

    fn shows_prompt_line(&self) -> bool {
        true
    }
}

fn typed(lines: &str) -> Vec<u8> {
    let without_tabs = lines.replace(TAB, FOUR_SPACES);
    format!("{}\r", without_tabs.replace('\n', "\r")).into_bytes()
}

fn complete_commands(text: &str) -> Vec<String> {
    let mut commands = vec![String::new()];
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        add_line(&mut commands, line);
    }
    commands.retain(|command| !command.is_empty());
    commands
}

fn add_line(commands: &mut Vec<String>, line: &str) {
    let last_unfinished = commands
        .last_mut()
        .filter(|command| !command.is_empty() && is_unfinished(command));
    let Some(command) = last_unfinished else {
        commands.push(line.into());
        return;
    };
    command.push('\n');
    command.push_str(line);
}

fn is_unfinished(text: &str) -> bool {
    let mut open_brackets = 0_usize;
    for line in text.lines().filter(|line| !is_comment(line)) {
        open_brackets = brackets_left_open(line, open_brackets);
    }
    let last_line = text.lines().last().unwrap_or_default();
    open_brackets > 0 || continues(last_line)
}

fn is_comment(line: &str) -> bool {
    let start = line.trim_start().to_lowercase();
    COMMENT_STARTS
        .iter()
        .any(|comment| start.starts_with(comment))
}

fn continues(line: &str) -> bool {
    let carets = line
        .chars()
        .rev()
        .take_while(|character| *character == CONTINUES_ON_NEXT_LINE)
        .count();
    carets % 2 == 1
}

fn brackets_left_open(line: &str, already_open: usize) -> usize {
    let mut open = already_open;
    let mut is_quoted = false;
    let mut is_escaped = false;
    for (position, character) in line.char_indices() {
        let is_active = !is_quoted && !is_escaped;
        open = match character {
            OPENING if is_active && starts_block(&line[..position]) => open + 1,
            CLOSING if is_active => open.saturating_sub(1),
            _ => open,
        };
        is_quoted ^= character == QUOTE && !is_escaped;
        is_escaped = is_active && character == CONTINUES_ON_NEXT_LINE;
    }
    open
}

fn starts_block(text_before: &str) -> bool {
    let text_before = text_before.trim().to_lowercase();
    let last_word = text_before.split_whitespace().last().unwrap_or_default();
    let is_after_separator = text_before.is_empty() || text_before.ends_with(COMMAND_SEPARATORS);
    let is_after_keyword = WORDS_BEFORE_BLOCKS.contains(&last_word);
    is_after_separator || is_after_keyword || text_before.starts_with(CONDITION_START)
}
