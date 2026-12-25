use std::path::Path;

use serde_json::Value;

use super::reporter::REPORT_WORD;
use super::rules::HookRules;
use crate::contract::agents::AgentId;

const PROGRAM_PLACE: &str = "{{program}}";
const COMMAND_PLACE: &str = "{{command}}";
const SCRIPT_PLACE: &str = "{{script}}";
const EMPTY_ANSWER: &str = "{}";

#[derive(Clone, Debug)]
pub struct HookText {
    program: String,
    command: String,
    mark: String,
}

impl HookText {
    pub fn new(program: &Path, agent: &AgentId) -> Self {
        let program = program.to_string_lossy().into_owned();
        let mark = format!("{REPORT_WORD} {}", agent.0);
        Self {
            command: silent_command(&program, &mark),
            program,
            mark,
        }
    }

    pub fn answering_as(self, rules: &HookRules) -> Self {
        if !rules.answers_with_json {
            return self;
        }
        Self {
            command: command_with_answer(&self.program, &self.mark),
            ..self
        }
    }

    pub(super) fn fill(&self, template: &str) -> String {
        template
            .replace(PROGRAM_PLACE, &as_json(&self.program))
            .replace(COMMAND_PLACE, &as_json(&self.command))
            .replace(SCRIPT_PLACE, &self.command)
    }

    pub(super) fn is_in(&self, text: &str) -> bool {
        text.contains(&self.mark)
    }
}

fn as_json(text: &str) -> String {
    Value::from(text).to_string()
}

#[cfg(unix)]
fn quoted(program: &str) -> String {
    const QUOTE_INSIDE_QUOTES: &str = r"'\''";
    format!("'{}'", program.replace('\'', QUOTE_INSIDE_QUOTES))
}

#[cfg(unix)]
fn silent_command(program: &str, call: &str) -> String {
    let program = quoted(program);
    format!("[ -x {program} ] && {program} {call} || true")
}

#[cfg(unix)]
fn command_with_answer(program: &str, call: &str) -> String {
    let program = quoted(program);
    format!("[ -x {program} ] && {program} {call} || echo '{EMPTY_ANSWER}'")
}

#[cfg(windows)]
fn quoted(program: &str) -> String {
    if program.contains(' ') {
        return format!("\"{program}\"");
    }
    program.into()
}

#[cfg(windows)]
fn silent_command(program: &str, call: &str) -> String {
    let program = quoted(program);
    format!("cmd /d /c \"if exist {program} {program} {call}\"")
}

#[cfg(windows)]
fn command_with_answer(program: &str, call: &str) -> String {
    let program = quoted(program);
    format!("cmd /d /c \"if exist {program} ({program} {call}) else echo {EMPTY_ANSWER}\"")
}
