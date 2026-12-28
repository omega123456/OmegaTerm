use gpui::{Context, SharedString};
use omegaterm_engine::contract::activity::{ExitStatus, FinishedCommand};
use omegaterm_engine::contract::identifiers::PaneId;

use super::pane_state::{PaneState, first_line_with_text};
use super::state::Application;

const STATUS_OF_A_LOST_LOGIN: ExitStatus = ExitStatus(255);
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
        let is_told_already = is_announced_as_notice || self.is_told_as_login_problem(result);
        if !is_told_already {
            self.say(result_of(finished), cx);
        }
    }

    fn is_told_as_login_problem(&self, result: &CommandResult<'_>) -> bool {
        let has_login_problem = self
            .pane(result.pane)
            .is_some_and(|state| state.login_problem().is_some());
        let exit_status = result.finished.known_exit_status();
        has_login_problem && exit_status == Some(STATUS_OF_A_LOST_LOGIN)
    }

    pub(super) fn say_login_notice(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        let label = self.pane(pane).and_then(PaneState::login_label);
        if let Some(label) = label {
            self.say(label, cx);
        }
        cx.notify();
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
