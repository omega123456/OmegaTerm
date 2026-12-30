use std::collections::VecDeque;
use std::io;
use std::path::{Path, PathBuf};

use portable_pty::CommandBuilder;

use super::adapter::{change_folder, question_about_files, started_by_its_script};
use super::questions::Question;
use crate::shells::adapter::{
    CommandPainter, CompletionQuestion, CompletionSource, EchoEnd, ShellAdapter, ShellCommand,
};

const LINE_BREAK: char = '\n';
const CLEAR_LINE: char = '\x15';
const ENTER: char = '\r';
const LONGEST_LINE: usize = 900;
const LETTERS_IN_A_PART: usize = 800;
const BEGIN_QUESTION: &str = "{ omegaterm_answer ";
const END_QUESTION: &str = " && :; } 2>/dev/null";
const RUN_COMMAND: &str = "; eval \"$omegaterm_command\"";
const GOES_ON_IN_NEXT_LINE: &str = "\\";

const GUARDED_BEGIN: &str = "omegaterm_try_command '";
const GUARDED_END: &str = "' 2>/dev/null && { omegaterm_before_eval; \
    eval \"$omegaterm_command\"; omegaterm_after_eval 2>/dev/null; }";
const GUARDED_PAYLOAD: usize = LONGEST_LINE - GUARDED_BEGIN.len() - GUARDED_END.len();

pub struct SimpleShell {
    home: PathBuf,
    needs_receipt: bool,
    waiting_lines: VecDeque<String>,
}

impl SimpleShell {
    pub const fn new(home: PathBuf) -> Self {
        Self {
            home,
            needs_receipt: false,
            waiting_lines: VecDeque::new(),
        }
    }

    pub const fn busybox(home: PathBuf) -> Self {
        let mut shell = Self::new(home);
        shell.needs_receipt = true;
        shell
    }
}

impl ShellAdapter for SimpleShell {
    fn launch(&mut self) -> io::Result<CommandBuilder> {
        Err(started_by_its_script())
    }

    fn submit(&mut self, command: &ShellCommand) -> io::Result<Vec<u8>> {
        self.waiting_lines = match self.needs_receipt {
            true => guarded_lines(&command.text),
            false => lines_of(&command.text),
        };
        Ok(self.next_lines().unwrap_or_default())
    }

    fn next_lines(&mut self) -> Option<Vec<u8>> {
        self.waiting_lines.pop_front().map(|line| typed(&line))
    }

    fn has_waiting_lines(&self) -> bool {
        !self.waiting_lines.is_empty()
    }

    fn forget_waiting_lines(&mut self) {
        self.waiting_lines.clear();
    }

    fn change_folder(&self, folder: &Path) -> String {
        change_folder(folder)
    }

    fn echo_end(&self) -> EchoEnd {
        EchoEnd::AfterTypedLine
    }

    fn reports_running_commands(&self) -> bool {
        false
    }

    fn painter(&self) -> CommandPainter {
        CommandPainter::Engine
    }

    fn completions(&self) -> CompletionSource {
        CompletionSource::Elsewhere
    }

    fn ask_for_completions(&mut self, question: CompletionQuestion<'_>) -> Option<Vec<u8>> {
        self.ask(&question_about_files(question, &self.home))
    }

    fn ask(&self, question: &Question) -> Option<Vec<u8>> {
        let unsupported = self.needs_receipt && matches!(question, Question::ReadChanges { .. });
        if unsupported {
            return None;
        }
        let encoded = question.in_octal();
        let line = match self.needs_receipt {
            true => format!("omegaterm_query '{encoded}' 2>/dev/null"),
            false => format!("{BEGIN_QUESTION}'{encoded}'{END_QUESTION}"),
        };
        can_be_typed(&line).then(|| typed(&line))
    }
}

pub(crate) fn cancel_busybox_parts() -> Vec<u8> {
    typed("omegaterm_cancel 2>/dev/null")
}

fn typed(line: &str) -> Vec<u8> {
    format!("{CLEAR_LINE}{line}{ENTER}").into_bytes()
}

fn guarded_lines(command: &str) -> VecDeque<String> {
    let encoded = Question::RunCommand(command.into()).in_octal();
    let mut rest = encoded.as_str();
    let mut lines = VecDeque::new();
    while rest.len() > GUARDED_PAYLOAD {
        let (part, remaining) = rest.split_at(GUARDED_PAYLOAD);
        lines.push_back(format!("omegaterm_part '{part}' 2>/dev/null"));
        rest = remaining;
    }
    lines.push_back(format!("{GUARDED_BEGIN}{rest}{GUARDED_END}"));
    lines
}

fn lines_of(command: &str) -> VecDeque<String> {
    let is_typed_as_it_is = command.split(LINE_BREAK).all(can_be_typed);
    if is_typed_as_it_is {
        return command.split(LINE_BREAK).map(Into::into).collect();
    }
    lines_with_parts_of(command)
}

fn can_be_typed(line: &str) -> bool {
    let is_printable = line.chars().all(|letter| matches!(letter, ' '..='~'));
    is_printable && line.len() <= LONGEST_LINE
}

fn lines_with_parts_of(command: &str) -> VecDeque<String> {
    let encoded = Question::RunCommand(command.into()).in_octal();
    let parts = encoded.as_bytes().chunks(LETTERS_IN_A_PART);
    let quoted_parts = parts.map(|part| {
        let part = String::from_utf8_lossy(part);
        format!("'{part}'{GOES_ON_IN_NEXT_LINE}")
    });
    let first_line = format!("{BEGIN_QUESTION}{GOES_ON_IN_NEXT_LINE}");
    let last_line = format!("{END_QUESTION}{RUN_COMMAND}");
    [first_line]
        .into_iter()
        .chain(quoted_parts)
        .chain([last_line])
        .collect()
}
