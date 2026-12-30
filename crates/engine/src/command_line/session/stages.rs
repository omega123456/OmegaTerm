use std::path::PathBuf;
use std::time::{Duration, Instant};

use jiff::ZonedDateTime;

use super::PaneSession;
use super::typing::CommandBeginning;
use crate::command_line::completions::TypedText;
use crate::command_line::outbox::FishMessage;
use crate::command_line::prompt::{PromptFacts, PromptLook};
use crate::contract::activity::{ExitStatus, FinishedCommand, PaneActivity, RunningCommand};
use crate::contract::events::PaneEvent;
use crate::shells::adapter::{CommandPainter, ShellCommand};

pub const INTERRUPT: &[u8] = b"\x03";
const TIME_TO_CANCEL: Duration = Duration::from_millis(250);
const TIME_FOR_A_PLAIN_PROMPT: Duration = Duration::from_millis(200);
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
    pub is_submitted_here: bool,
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
            is_submitted_here: false,
            origin: CommandOrigin::Person,
            started: Instant::now(),
        })
    }

    pub fn while_set_aside(before: &Self) -> Self {
        if before.is_running() {
            return before.clone();
        }
        Self::Running(StartedCommand {
            text: None,
            is_submitted_here: false,
            origin: CommandOrigin::CommandLine,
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

    pub fn submitted_text(&self) -> Option<&str> {
        match self {
            Self::Running(command) if command.is_submitted_here => command.text.as_deref(),
            _ => None,
        }
    }

    pub(super) fn command_text(&self) -> Option<String> {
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
        let level = self.levels.current_mut();
        let is_waiting = matches!(level.stage, Stage::Typing);
        if !is_waiting {
            return;
        }
        level.completing.close();
        self.expects_submission = false;
        self.view.runs_when_drawn = false;
        if level.adapter.is_unfinished(&text) {
            self.view.freeze(level.fish.as_mut());
            self.continue_typing(text);
            return;
        }
        let painted = self.painted_command(&text);
        self.submit(ShellCommand { text, painted }, CommandOrigin::Person);
    }

    fn painted_command(&mut self, text: &str) -> String {
        let Some(fish) = &mut self.levels.current_mut().fish else {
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
        let level = self.levels.current_mut();
        self.view.freeze(level.fish.as_mut());
        let submission = Submission {
            command,
            origin,
            sent: Instant::now(),
        };
        let must_wait = level.echo.is_discarding() || !level.takes_commands();
        if must_wait {
            self.view.waiting_submission = Some(submission);
            level.stage = Stage::Typing;
            return;
        }
        self.send_to_shell(submission);
    }

    pub(super) fn send_to_shell(&mut self, submission: Submission) {
        let level = self.levels.current_mut();
        let typed = match level.adapter.submit(&submission.command) {
            Ok(typed) => typed,
            Err(error) => {
                log::warn!("a command could not be passed to its shell: {error}");
                return;
            }
        };
        level.echo.line_sent(&typed);
        if level.echo.is_hiding() {
            self.shell.emulator.clear_bracketed_paste();
        }
        self.shell.write(typed);
        level.stage = Stage::Submitted(submission);
        let has_parts = level.adapter.has_waiting_lines();
        if let Some(shell) = level.elsewhere.as_mut().filter(|_| has_parts) {
            shell.expect_guarded_prompt();
        }
        if let Some(shell) = &mut level.elsewhere {
            shell.expect_confirmation();
        }
        let is_running_at_once = level.adapter.painter() == CommandPainter::Nobody;
        if is_running_at_once {
            self.begin_running();
        }
    }

    pub(super) fn begin_running(&mut self) {
        let is_submitted = matches!(self.levels.current().stage, Stage::Submitted(_));
        if is_submitted {
            self.count_as_running();
            self.release_held_input();
            self.note_change();
        }
    }

    fn count_as_running(&mut self) {
        let Stage::Submitted(submission) = &self.levels.current().stage else {
            return;
        };
        let submission = submission.clone();
        self.leave_prompt_elsewhere();
        let level = self.levels.current_mut();
        let is_from_person = submission.origin == CommandOrigin::Person;
        level.command_beginning = CommandBeginning::now();
        level.stage = Stage::Running(StartedCommand {
            text: is_from_person.then(|| submission.command.text.clone()),
            is_submitted_here: true,
            origin: submission.origin,
            started: submission.sent,
        });
        if is_from_person {
            self.show_command(&submission);
        }
        let held_output = self.levels.current_mut().echo.release();
        self.show_output(&held_output);
        self.report_activity();
        self.note_change();
    }

    fn show_command(&mut self, submission: &Submission) {
        self.view.thaw();
        let level = self.levels.current_mut();
        if let Some(fish) = &mut level.fish {
            fish.forget_prompt();
        }
        let is_engine_painting = level.adapter.painter() == CommandPainter::Engine;
        self.forget_program_details();
        if is_engine_painting {
            self.show_output(submission.command.painted.as_bytes());
        }
        let is_empty = submission.command.text.trim().is_empty();
        if !is_empty {
            self.forget_login_notice();
        }
        self.remember(&submission.command.text);
    }

    fn remember(&mut self, command: &str) {
        let is_kept_private = command.starts_with(' ');
        if is_kept_private || command.trim().is_empty() {
            return;
        }
        self.levels
            .current_mut()
            .tell_fish(FishMessage::Remember(command.into()));
    }

    pub(super) fn shell_is_unfinished(&mut self) {
        let level = self.levels.current_mut();
        let is_command_open = matches!(level.stage, Stage::Submitted(_) | Stage::Running(_));
        if !is_command_open || level.echo.is_hiding() {
            return;
        }
        let text = level.stage.command_text().unwrap_or_default();
        if self.sends_next_lines() {
            return;
        }
        self.leave_prompt_elsewhere();
        self.cancel_shell_input();
        self.continue_typing(text);
    }

    pub(super) fn sends_next_lines(&mut self) -> bool {
        let level = self.levels.current_mut();
        let Some(lines) = level.adapter.next_lines() else {
            return false;
        };
        level.echo.line_sent(&lines);
        let is_submitted = matches!(level.stage, Stage::Submitted(_));
        if let Some(shell) = level.elsewhere.as_mut().filter(|_| is_submitted) {
            shell.expect_confirmation();
        }
        let is_last = !level.adapter.has_waiting_lines();
        if let Some(shell) = level.elsewhere.as_mut().filter(|_| !is_last) {
            shell.expect_guarded_prompt();
        }
        self.shell.write(lines);
        if is_last {
            self.release_held_input();
        }
        true
    }

    fn goes_on_after_prompt(&mut self) -> bool {
        let level = self.levels.current();
        let waits_until_shell_listens =
            level.elsewhere.is_some() && level.adapter.has_waiting_lines();
        waits_until_shell_listens || self.sends_next_lines()
    }

    fn cancel_shell_input(&mut self) {
        let echo = &mut self.levels.current_mut().echo;
        echo.discard_until_released(Instant::now());
        self.shell.write(INTERRUPT);
    }

    pub(super) fn cancel_again_due(&self) -> Option<Instant> {
        let since = self.levels.current().echo.discarding_since()?;
        Some(since + TIME_TO_CANCEL)
    }

    pub(super) fn cancel_again_when_ignored(&mut self, now: Instant) {
        if self.cancel_again_due().is_some_and(|due| due <= now) {
            self.cancel_shell_input();
        }
    }

    pub(super) fn continue_typing(&mut self, text: String) {
        self.levels.current_mut().stage = Stage::Typing;
        let text = format!("{text}\n");
        let cursor = text.chars().count();
        self.levels
            .current_mut()
            .tell_fish(FishMessage::Edit(TypedText { text, cursor }));
        self.refresh_prompt();
        self.report_activity();
        self.release_held_input();
        self.note_change();
    }

    pub(super) fn shell_is_ready(&mut self, ready: ReadyShell) {
        let level = self.levels.current_mut();
        match &level.stage {
            Stage::Ended(_) => return,
            Stage::Typing if level.echo.is_discarding() => {
                self.finish_cancelling();
                return;
            }
            Stage::Typing => {
                self.follow_unasked_change(ready);
                return;
            }
            Stage::Submitted(_) if level.echo.is_hiding() => return,
            Stage::Submitted(_) if level.adapter.reports_running_commands() => {
                self.begin_running();
            }
            Stage::Submitted(_) => self.count_as_running(),
            Stage::Starting | Stage::Running(_) => {}
        }
        if self.goes_on_after_prompt() {
            return;
        }
        self.note_first_prompt(&ready.folder);
        self.finish_command(ready.status);
        let facts = &mut self.levels.current_mut().facts;
        facts.shell_prompt = ready.shell_prompt;
        facts.prompt_appeared = Some(ZonedDateTime::now().time());
        self.use_folder(ready.folder.clone());
        self.levels.current_mut().stage = Stage::Typing;
        self.report_place();
        self.report_activity();
        self.refresh_prompt();
        self.ask_for_changes();
        self.type_first_command();
        self.run_strict_first_command(&ready.folder);
        self.release_held_input();
        self.note_change();
    }

    fn follow_unasked_change(&mut self, ready: ReadyShell) {
        let facts = &mut self.levels.current_mut().facts;
        if ready.folder == facts.folder {
            return;
        }
        facts.last_status = ready.status;
        facts.last_duration = None;
        self.use_folder(ready.folder);
        self.refresh_prompt();
        self.ask_for_changes();
        self.note_change();
    }

    pub(super) fn follow_unasked_command(&mut self) {
        let level = self.levels.current();
        let is_waiting = matches!(level.stage, Stage::Typing) && !level.echo.is_discarding();
        if !is_waiting {
            return;
        }
        self.leave_prompt_elsewhere();
        let level = self.levels.current_mut();
        if let Some(fish) = &mut level.fish {
            fish.forget_prompt();
        }
        level.stage = Stage::Running(StartedCommand {
            text: None,
            is_submitted_here: false,
            origin: CommandOrigin::Person,
            started: Instant::now(),
        });
        self.forget_program_details();
        self.forget_login_notice();
        self.report_activity();
        self.note_change();
    }

    fn finish_cancelling(&mut self) {
        let level = self.levels.current_mut();
        level.echo.release();
        if !level.takes_commands() {
            return;
        }
        if let Some(submission) = self.view.waiting_submission.take() {
            self.send_to_shell(submission);
        }
    }

    fn finish_command(&mut self, status: Option<ExitStatus>) {
        let level = self.levels.current_mut();
        let is_engine_painting = level.adapter.painter() == CommandPainter::Engine;
        let held_output = level.echo.release();
        self.show_output(&held_output);
        if is_engine_painting {
            self.finish_open_line();
        }
        let level = self.levels.current_mut();
        let Stage::Running(command) = &level.stage else {
            return;
        };
        if command.origin == CommandOrigin::CommandLine {
            return;
        }
        if !level.lies_above_another_shell() {
            self.repeated_login = None;
        }
        level.facts.last_status = status;
        let is_empty = command
            .text
            .as_ref()
            .is_some_and(|text| text.trim().is_empty());
        if is_empty {
            level.facts.last_duration = None;
            return;
        }
        let finished = command.finished_with(status);
        level.facts.last_duration = Some(finished.duration);
        self.events.send(PaneEvent::CommandFinished(finished));
    }

    pub(super) fn refresh_prompt(&mut self) {
        let prompt = self.prompt_text();
        self.show_prompt(prompt);
    }

    pub(super) fn redraw_prompt(&mut self) {
        if !self.levels.current().is_fish_waiting() {
            return;
        }
        let prompt = self.prompt_text();
        if prompt == self.view.prompt {
            return;
        }
        self.view.freeze(self.levels.current_mut().fish.as_mut());
        self.show_prompt(prompt);
        self.note_change();
    }

    fn show_prompt(&mut self, prompt: String) {
        self.view.prompt.clone_from(&prompt);
        let level = self.levels.current_mut();
        let folder = level.facts.folder.clone();
        level.tell_fish(FishMessage::Prompt { folder, prompt });
    }

    fn prompt_text(&self) -> String {
        let level = self.levels.current();
        let known = &level.facts;
        let facts = PromptFacts {
            user: level.identity.user.clone(),
            server: level.identity.location.server_name(),
            folder: known.folder.clone(),
            home: self.home_of_shell(),
            branch: known.place.branch.clone(),
            changes: level.changes_here(),
            last_status: known.last_status,
            last_duration: known.last_duration,
            appeared: known.prompt_appeared,
            shell_prompt: self.shown_shell_prompt(),
            is_elsewhere: level.is_asked_through_the_terminal(),
            has_something_above: self.has_output_above_prompt(),
        };
        facts.text(&PromptLook {
            settings: &self.setup.options.prompt,
            columns: self.setup.size.columns.into(),
        })
    }

    pub(super) fn home_of_shell(&self) -> PathBuf {
        let level = self.levels.current();
        if level.is_asked_through_the_terminal() {
            return level.facts.home.clone();
        }
        self.setup.places.home.clone()
    }

    fn shown_shell_prompt(&self) -> String {
        if !self.setup.options.choices.shows_shell_prompt {
            return String::new();
        }
        self.levels.current().facts.shell_prompt.clone()
    }

    pub(super) fn plain_first_command_due(&self) -> Option<Instant> {
        let is_waiting = self.setup.launch.first_command.is_some() && !self.has_hidden_fish();
        let tells_when_ready = self.levels.current().adapter.reports_first_prompt();
        let waits_for_silence = is_waiting && !tells_when_ready;
        let last_output = self.facts.last_output.filter(|_| waits_for_silence)?;
        Some(last_output + TIME_FOR_A_PLAIN_PROMPT)
    }

    pub(super) fn write_plain_first_command_when_due(&mut self, now: Instant) {
        let is_due = self.plain_first_command_due().is_some_and(|due| due <= now);
        if is_due {
            self.write_plain_first_command();
        }
    }

    pub(super) fn write_plain_first_command(&mut self) {
        if let Some(command) = self.setup.launch.first_command.take() {
            self.shell.write(format!("{command}\r"));
        }
    }

    fn type_first_command(&mut self) {
        if self.is_above_the_shell_that_logs_in() {
            return;
        }
        let Some(text) = self.setup.launch.first_command.take() else {
            return;
        };
        let cursor = text.chars().count();
        self.levels
            .current_mut()
            .tell_fish(FishMessage::Edit(TypedText { text, cursor }));
        self.view.runs_when_drawn = true;
    }
}
