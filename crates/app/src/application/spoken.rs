use gpui::{Context, SharedString};
use omegaterm_engine::contract::activity::{ExitStatus, FinishedCommand};
use omegaterm_engine::contract::identifiers::PaneId;

use super::pane_state::first_line_with_text;
use super::state::Application;

const UNNAMED_COMMAND: &str = "The command";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SpokenText {
    pub number: u64,
    pub text: SharedString,
}

pub(super) struct CommandResult<'event> {
    pub pane: PaneId,
    pub finished: &'event FinishedCommand,
}

impl SpokenText {
    fn followed_by(&self, text: SharedString) -> Self {
        Self {
            number: self.number + 1,
            text,
        }
    }
}

impl Application {
    pub const fn spoken(&self) -> &SpokenText {
        &self.spoken
    }

    pub fn say(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.spoken = self.spoken.followed_by(text.into());
        cx.notify();
    }

    pub(super) fn say_result(&mut self, result: &CommandResult<'_>, cx: &mut Context<Self>) {
        let CommandResult { pane, finished } = *result;
        let is_announced_as_notice =
            self.has_agent(pane) && has_failed(finished) && !self.can_be_seen(pane);
        if !is_announced_as_notice {
            self.say(result_of(finished), cx);
        }
    }
}

fn has_failed(finished: &FinishedCommand) -> bool {
    finished
        .known_exit_status()
        .is_some_and(|status| !status.is_success())
}

fn result_of(finished: &FinishedCommand) -> String {
    let command = finished
        .text
        .as_deref()
        .and_then(first_line_with_text)
        .unwrap_or(UNNAMED_COMMAND);
    match finished.known_exit_status() {
        None => format!("{command} ended"),
        Some(ExitStatus::SUCCESS) => format!("{command} finished"),
        Some(ExitStatus(code)) => format!("{command} failed with exit code {code}"),
    }
}
