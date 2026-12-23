use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::PaneSession;
use super::typing::CommandBeginning;
use crate::command_line::completions::TypedText;
use crate::command_line::outbox::FishMessage;
use crate::command_line::prompt::PromptFacts;
use crate::contract::activity::{ExitStatus, FinishedCommand, PaneActivity, RunningCommand};
use crate::contract::events::PaneEvent;
use crate::shells::adapter::{CommandPainter, ShellCommand};

const INTERRUPT: &[u8] = b"\x03";
const TIME_TO_CANCEL: Duration = Duration::from_millis(250);
const LEAVING_COMMANDS: [&str; 3] = ["exit", "logout", "bye"];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CommandOrigin {
    Person,
    CommandLine,
}

#[derive(Clone, Debug)]
pub struct Submission {
    pub command: ShellCommand,
    pub origin: CommandOrigin,
    pub sent: Instant,
}

#[derive(Clone, Debug)]
pub struct StartedCommand {
    pub text: Option<String>,
    pub origin: CommandOrigin,
    pub started: Instant,
}

impl StartedCommand {
    pub fn finished_with(&self, status: Option<ExitStatus>) -> FinishedCommand {
        FinishedCommand {
            text: self.text.clone(),
            exit_status: status.unwrap_or(ExitStatus::SUCCESS),
            is_exit_status_known: status.is_some(),
            duration: self.started.elapsed(),
        }
    }
}

#[derive(Clone, Debug)]
pub enum Stage {
    Starting,
    Typing,
    Submitted(Submission),
    Running(StartedCommand),
    Ended(ExitStatus),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReadyShell {
    pub status: Option<ExitStatus>,
    pub folder: PathBuf,
    pub shell_prompt: String,
}

impl Stage {
    pub fn for_plain_terminal(is_running: bool, text: Option<String>) -> Self {
        if !is_running {
            return Self::Typing;
        }
        Self::Running(StartedCommand {
            text,
            origin: CommandOrigin::Person,
            started: Instant::now(),
        })
    }

    pub fn activity(&self) -> PaneActivity {
        match self {
            Self::Starting => PaneActivity::Starting,
            Self::Typing | Self::Submitted(_) => PaneActivity::WaitingForCommand,
            Self::Running(command) if command.origin == CommandOrigin::CommandLine => {
                PaneActivity::WaitingForCommand
            }
            Self::Running(command) => PaneActivity::Running(RunningCommand {
                text: command.text.clone(),
                started: command.started,
            }),
            Self::Ended(status) => PaneActivity::Ended(*status),
        }
    }

    pub const fn is_running(&self) -> bool {
        matches!(self, Self::Running(_))
    }

    pub const fn running_since(&self) -> Option<Instant> {
        match self {
            Self::Running(command) => Some(command.started),
            _ => None,
        }
    }

    fn command_text(&self) -> Option<String> {
        match self {
            Self::Submitted(submission) => Some(submission.command.text.clone()),
            Self::Running(command) => command.text.clone(),
            _ => None,
        }
    }

    pub fn is_leaving(&self) -> bool {
        self.command_text().is_some_and(|text| {
            text.split_whitespace()
                .next()
                .is_some_and(|command| LEAVING_COMMANDS.contains(&command))
        })
    }
}

impl PaneSession {
    pub(super) fn submit_typed(&mut self, text: String) {
        let is_waiting = matches!(self.stage, Stage::Typing);
        if !is_waiting {
            return;
        }
        self.completing.close();
        if self.shell.adapter.is_unfinished(&text) {
            self.view.freeze(self.fish.as_mut());
            self.continue_typing(text);
            return;
        }
        let painted = self.painted_command(&text);
        self.submit(ShellCommand { text, painted }, CommandOrigin::Person);
    }

    fn painted_command(&mut self, text: &str) -> String {
        let Some(fish) = &mut self.fish else {
            return String::new();
        };
        let command = fish.drawn_command().paint(text);
        let prompt = self.view.prompt.replace('\n', "\r\n");
        format!("{prompt}{command}\r\n")
    }

    pub(super) fn submit_for_command_line(&mut self, text: String) {
        let command = ShellCommand {
            text,
            painted: String::new(),
        };
        self.submit(command, CommandOrigin::CommandLine);
    }

    fn submit(&mut self, command: ShellCommand, origin: CommandOrigin) {
        self.view.freeze(self.fish.as_mut());
        let submission = Submission {
            command,
            origin,
            sent: Instant::now(),
        };
        if self.shell.echo.is_discarding() {
            self.view.waiting_submission = Some(submission);
            self.stage = Stage::Typing;
            return;
        }
        self.send_to_shell(submission);
    }

    fn send_to_shell(&mut self, submission: Submission) {
        self.shell.echo.command_sent();
        match self.shell.adapter.submit(&submission.command) {
            Ok(typed) => self.shell.write(typed),
            Err(error) => {
                log::warn!("a command could not be passed to its shell: {error}");
                return;
            }
        }
        self.stage = Stage::Submitted(submission);
        let is_running_at_once = self.shell.adapter.painter() == CommandPainter::Nobody;
        if is_running_at_once {
            self.begin_running();
        }
    }

    pub(super) fn begin_running(&mut self) {
        let Stage::Submitted(submission) = &self.stage else {
            return;
        };
        let submission = submission.clone();
        let is_from_person = submission.origin == CommandOrigin::Person;
        self.command_beginning = CommandBeginning::now();
        self.stage = Stage::Running(StartedCommand {
            text: is_from_person.then(|| submission.command.text.clone()),
            origin: submission.origin,
            started: submission.sent,
        });
        if is_from_person {
            self.show_command(&submission);
        }
        let held_output = self.shell.echo.release();
        self.show_output(&held_output);
        self.events.activity_changed(&self.stage.activity());
        self.release_held_input();
        self.note_change();
    }

    fn show_command(&mut self, submission: &Submission) {
        self.view.thaw();
        if let Some(fish) = &mut self.fish {
            fish.forget_prompt();
        }
        self.forget_program_details();
        if self.shell.adapter.painter() == CommandPainter::Engine {
            self.show_output(submission.command.painted.as_bytes());
        }
        self.remember(&submission.command.text);
    }

    fn remember(&mut self, command: &str) {
        let is_kept_private = command.starts_with(' ');
        if is_kept_private || command.trim().is_empty() {
            return;
        }
        self.tell_fish(FishMessage::Remember(command.into()));
    }

    pub(super) fn shell_is_unfinished(&mut self) {
        let is_command_open = matches!(self.stage, Stage::Submitted(_) | Stage::Running(_));
        if !is_command_open || self.shell.echo.is_hiding() {
            return;
        }
        let text = self.stage.command_text().unwrap_or_default();
        self.shell.adapter.forget_waiting_lines();
        self.cancel_shell_input();
        self.continue_typing(text);
    }

    fn cancel_shell_input(&mut self) {
        self.shell.echo.discard_until_released(Instant::now());
        self.shell.write(INTERRUPT);
    }

    pub(super) fn cancel_again_due(&self) -> Option<Instant> {
        let since = self.shell.echo.discarding_since()?;
        Some(since + TIME_TO_CANCEL)
    }

    pub(super) fn cancel_again_when_ignored(&mut self, now: Instant) {
        if self.cancel_again_due().is_some_and(|due| due <= now) {
            self.cancel_shell_input();
        }
    }

    pub(super) fn continue_typing(&mut self, text: String) {
        self.stage = Stage::Typing;
        let text = format!("{text}\n");
        let cursor = text.chars().count();
        self.tell_fish(FishMessage::Edit(TypedText { text, cursor }));
        self.refresh_prompt();
        self.events.activity_changed(&self.stage.activity());
        self.release_held_input();
        self.note_change();
    }

    pub(super) fn shell_is_ready(&mut self, ready: ReadyShell) {
        match &self.stage {
            Stage::Ended(_) => return,
            Stage::Typing if self.shell.echo.is_discarding() => {
                self.finish_cancelling();
                return;
            }
            Stage::Typing => {
                self.follow_unasked_change(ready);
                return;
            }
            Stage::Submitted(_) if self.shell.echo.is_hiding() => return,
            Stage::Submitted(_) => self.begin_running(),
            Stage::Starting | Stage::Running(_) => {}
        }
        if let Some(lines) = self.shell.adapter.next_lines() {
            self.shell.write(lines);
            return;
        }
        self.finish_command(ready.status);
        self.facts.shell_prompt = ready.shell_prompt;
        self.use_folder(ready.folder);
        self.stage = Stage::Typing;
        self.events.activity_changed(&self.stage.activity());
        self.refresh_prompt();
        self.type_first_command();
        self.release_held_input();
        self.note_change();
    }

    fn follow_unasked_change(&mut self, ready: ReadyShell) {
        if ready.folder == self.facts.folder {
            return;
        }
        self.facts.last_status = ready.status;
        self.use_folder(ready.folder);
        self.refresh_prompt();
        self.note_change();
    }

    pub(super) fn follow_unasked_command(&mut self) {
        let is_waiting = matches!(self.stage, Stage::Typing) && !self.shell.echo.is_discarding();
        if !is_waiting {
            return;
        }
        if let Some(fish) = &mut self.fish {
            fish.forget_prompt();
        }
        self.forget_program_details();
        self.stage = Stage::Running(StartedCommand {
            text: None,
            origin: CommandOrigin::Person,
            started: Instant::now(),
        });
        self.events.activity_changed(&self.stage.activity());
        self.note_change();
    }

    fn finish_cancelling(&mut self) {
        self.shell.echo.release();
        if let Some(submission) = self.view.waiting_submission.take() {
            self.send_to_shell(submission);
        }
    }

    fn finish_command(&mut self, status: Option<ExitStatus>) {
        let held_output = self.shell.echo.release();
        self.show_output(&held_output);
        let is_engine_painting = self.shell.adapter.painter() == CommandPainter::Engine;
        if is_engine_painting {
            self.finish_open_line();
        }
        let Stage::Running(command) = &self.stage else {
            return;
        };
        if command.origin == CommandOrigin::CommandLine {
            return;
        }
        self.facts.last_status = status;
        let is_empty = command
            .text
            .as_ref()
            .is_some_and(|text| text.trim().is_empty());
        if is_empty {
            return;
        }
        let finished = command.finished_with(status);
        self.events.send(PaneEvent::CommandFinished(finished));
    }

    pub(super) fn refresh_prompt(&mut self) {
        let facts = PromptFacts {
            folder: self.facts.folder.clone(),
            home: self.setup.places.home.clone(),
            branch: self.facts.place.branch.clone(),
            last_status: self.facts.last_status,
            shell_prompt: self.shown_shell_prompt(),
        };
        self.view.prompt = facts.text();
        self.tell_fish(FishMessage::Prompt {
            folder: self.facts.folder.clone(),
            prompt: self.view.prompt.clone(),
        });
    }

    fn shown_shell_prompt(&self) -> String {
        if !self.setup.options.shows_shell_prompt {
            return String::new();
        }
        self.facts.shell_prompt.clone()
    }

    fn type_first_command(&mut self) {
        let Some(text) = self.setup.launch.first_command.take() else {
            return;
        };
        let cursor = text.chars().count();
        self.tell_fish(FishMessage::Edit(TypedText { text, cursor }));
        self.view.runs_when_drawn = true;
    }
}
