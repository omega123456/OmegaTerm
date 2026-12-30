use std::collections::BTreeSet;
use std::io;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::PaneSession;
use super::early_text::EarlyText;
use super::levels::{ShellLevel, ShellLocation};
use super::shell_side::ready_shell;
use super::stages::{CommandOrigin, Stage};
use super::typing::HeldInput;
use crate::command_line::completions::git::GitCompletions;
use crate::command_line::completions::remote_files;
use crate::command_line::completions::{FoundCompletions, TypedText};
use crate::command_line::echo::TypedLine;
use crate::command_line::history_names;
use crate::command_line::prompt::{PromptUser, short_folder_elsewhere};
use crate::contract::activity::ExitStatus;
use crate::contract::events::PaneEvent;
use crate::contract::remote::ShownFolder;
use crate::contract::shells::CommandLineKind;
use crate::git_changes::FoundChanges;
use crate::project::{PlaceElsewhere, ProjectFacts, ReportedWorkingCopy};
use crate::shells::adapter::{CompletionQuestion, EchoEnd};
use crate::shells::names::{NamesInParts, NamesPart};
use crate::shells::remote::adapter::adapter_elsewhere;
use crate::shells::remote::linux_folder::linux_folder;
use crate::shells::remote::questions::{
    Marker, MarkerChange, Markers, Question, ShellAnswer, ShellChoices,
};
use crate::shells::remote::simple_shell::cancel_busybox_parts;
use crate::shells::remote::start::{Announcement, Hooks, LoginShell};
use crate::shells::secret::is_secret;
use crate::terminal::messages::Message;

const LINE_BREAK: char = '\n';
const ENTER: &str = "\r";
const LONGEST_WAIT_FOR_LOGIN: Duration = Duration::from_secs(120);
const LONGEST_WAIT_FOR_ANSWERS: Duration = Duration::from_secs(3);
const LONGEST_WAIT_FOR_CHANGES: Duration = Duration::from_millis(300);

#[derive(Clone, Copy, Debug)]
pub struct Patience {
    pub for_answers: Duration,
    pub for_changes: Duration,
}

impl Default for Patience {
    fn default() -> Self {
        Self {
            for_answers: LONGEST_WAIT_FOR_ANSWERS,
            for_changes: LONGEST_WAIT_FOR_CHANGES,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Arrival {
    NotAnnounced,
    ReceivingHooks,
    HooksArrived(Instant),
}

#[derive(Clone, Debug)]
enum Subject {
    Setting,
    Completions(u64),
    Changes { repository: PathBuf },
}

#[derive(Debug)]
struct NextQuestion {
    subject: Subject,
    typed: Vec<u8>,
}

#[derive(Debug)]
struct OpenQuestion {
    number: u64,
    subject: Subject,
    asked: Instant,
    echoed_line: Option<TypedLine>,
    is_answered: bool,
    held_output: Vec<u8>,
    given_up: Instant,
}

impl OpenQuestion {
    fn output_of_others(self) -> Vec<u8> {
        let Some(echoed_line) = &self.echoed_line else {
            return self.output_without_line_break();
        };
        let end_of_echo = echoed_line.end_of_echo(&self.held_output);
        self.held_output[end_of_echo.unwrap_or_default()..].to_vec()
    }

    fn output_without_line_break(self) -> Vec<u8> {
        let line_break = self
            .held_output
            .iter()
            .position(|byte| *byte != b'\r')
            .filter(|position| self.held_output[*position] == b'\n');
        let Some(position) = line_break.filter(|_| self.is_answered) else {
            return self.held_output;
        };
        self.held_output[position + 1..].to_vec()
    }
}

#[derive(Debug)]
enum Attention {
    Away,
    ReportingNames { until: Instant },
    Listening,
    Asked(OpenQuestion),
    Submitted { until: Instant },
}

impl Attention {
    const fn until(&self) -> Option<Instant> {
        match self {
            Self::Away | Self::Listening => None,
            Self::ReportingNames { until } | Self::Submitted { until } => Some(*until),
            Self::Asked(question) => Some(question.given_up),
        }
    }
}

#[derive(Debug, Default)]
struct GuardedPrompt {
    sequence: u64,
    waiting: Option<PromptWait>,
}

#[derive(Debug)]
struct PromptWait {
    until: Instant,
    phase: PromptPhase,
    discard_parts: bool,
}

#[derive(Debug, PartialEq)]
enum PromptPhase {
    Report,
    Receipt,
}

impl GuardedPrompt {
    fn deadline(&self) -> Option<Instant> {
        self.waiting.as_ref().map(|wait| wait.until)
    }

    fn wait_for_report(&mut self, patience: Duration) {
        self.waiting = Some(PromptWait {
            until: Instant::now() + patience,
            phase: PromptPhase::Report,
            discard_parts: false,
        });
    }

    fn accepts(&self, number: &str, token: &str) -> bool {
        let announced = self
            .waiting
            .as_ref()
            .is_some_and(|wait| wait.phase == PromptPhase::Receipt);
        !announced && number.parse::<u64>().ok() == Some(self.sequence) && is_secret(token)
    }

    fn expect(&mut self, report: &Message, patience: Duration) -> Option<Message> {
        let (number, rest) = report.body.split_once(';')?;
        let (token, result) = rest.split_once(';')?;
        if !self.accepts(number, token) {
            return None;
        }
        let discard_parts = self.waiting.as_ref().is_some_and(|wait| wait.discard_parts);
        let until = Instant::now() + patience;
        let phase = PromptPhase::Receipt;
        self.waiting = Some(PromptWait {
            until,
            phase,
            discard_parts,
        });
        Some(Message {
            secret: report.secret.clone(),
            kind: "confirmed".into(),
            body: result.into(),
        })
    }

    fn confirm(&mut self) -> Option<PromptWait> {
        let wait = self.waiting.take()?;
        if wait.phase != PromptPhase::Receipt {
            return None;
        }
        self.sequence += 1;
        Some(wait)
    }
}

#[derive(Debug)]
pub struct ShellElsewhere {
    guarded: Option<GuardedPrompt>,
    patience: Patience,
    arrival: Arrival,
    attention: Attention,
    names: NamesInParts,
    working_copy: ReportedWorkingCopy,
    markers: Markers,
    wanted_completions: Option<u64>,
    wanted_changes: Option<PathBuf>,
    slow_repositories: BTreeSet<PathBuf>,
    last_question: u64,
    early_text: Option<EarlyText>,
}

impl ShellElsewhere {
    pub fn starting(patience: Patience) -> Self {
        Self {
            guarded: None,
            patience,
            arrival: Arrival::NotAnnounced,
            attention: Attention::Away,
            names: NamesInParts::default(),
            working_copy: ReportedWorkingCopy::default(),
            markers: ShellChoices::default().markers(),
            wanted_completions: None,
            wanted_changes: None,
            slow_repositories: BTreeSet::new(),
            last_question: 0,
            early_text: None,
        }
    }

    fn note_arrived_hooks(&mut self) {
        self.arrival = Arrival::HooksArrived(Instant::now());
        if let Some(guard) = &mut self.guarded {
            guard.wait_for_report(LONGEST_WAIT_FOR_LOGIN);
        }
    }

    pub const fn take_early_text(&mut self) -> Option<EarlyText> {
        self.early_text.take()
    }

    const fn has_announced_itself(&self) -> bool {
        !matches!(self.arrival, Arrival::NotAnnounced)
    }

    pub const fn hooks_arrived(&self) -> Option<Instant> {
        match self.arrival {
            Arrival::HooksArrived(arrived) => Some(arrived),
            Arrival::NotAnnounced | Arrival::ReceivingHooks => None,
        }
    }

    pub const fn is_listening(&self) -> bool {
        matches!(self.attention, Attention::Listening)
    }

    fn expect_names(&mut self) {
        let is_asked = matches!(self.attention, Attention::Asked(_));
        if !is_asked {
            let until = Instant::now() + self.patience.for_answers;
            self.attention = Attention::ReportingNames { until };
        }
    }

    pub fn expect_guarded_prompt(&mut self) {
        if let Some(guard) = &mut self.guarded {
            guard.wait_for_report(self.patience.for_answers);
        }
    }

    pub fn expect_confirmation(&mut self) {
        let until = Instant::now() + self.patience.for_answers;
        self.attention = Attention::Submitted { until };
    }

    fn note_changed_marker(&mut self, wanted: ShellChoices) -> Option<Marker> {
        let mut wanted_and_known = wanted.markers().into_iter().zip(&mut self.markers);
        let (wanted, known) = wanted_and_known.find(|(wanted, known)| wanted != *known)?;
        *known = wanted;
        Some(wanted)
    }

    const fn next_question_number(&mut self) -> u64 {
        self.last_question += 1;
        self.last_question
    }

    fn wait_for_answer(&mut self, subject: Subject, echoed_line: Option<TypedLine>) {
        let now = Instant::now();
        self.attention = Attention::Asked(OpenQuestion {
            number: self.last_question,
            subject,
            asked: now,
            echoed_line,
            is_answered: false,
            held_output: Vec::new(),
            given_up: now + self.patience.for_answers,
        });
    }

    fn note_answer(&mut self, number: u64) -> Option<Subject> {
        self.note_slow_repository();
        let Attention::Asked(question) = &mut self.attention else {
            return None;
        };
        if question.number != number {
            return None;
        }
        question.is_answered = true;
        Some(question.subject.clone())
    }

    fn note_slow_repository(&mut self) {
        let Attention::Asked(question) = &self.attention else {
            return;
        };
        let is_slow = !question.is_answered && question.asked.elapsed() > self.patience.for_changes;
        let Subject::Changes { repository } = &question.subject else {
            return;
        };
        if is_slow {
            self.slow_repositories.insert(repository.clone());
        }
    }

    const fn is_waiting_for_answer(&self) -> bool {
        matches!(&self.attention, Attention::Asked(question) if !question.is_answered)
    }

    fn turn_to(&mut self, attention: Attention) -> Vec<u8> {
        match std::mem::replace(&mut self.attention, attention) {
            Attention::Asked(question) => question.output_of_others(),
            _ => Vec::new(),
        }
    }
}

impl ShellLevel {
    pub(super) fn waits_for_guarded_prompt(&self) -> bool {
        self.elsewhere
            .as_ref()
            .and_then(|shell| shell.guarded.as_ref())
            .is_some_and(|guard| guard.waiting.is_some())
    }

    pub(super) fn cancel_parts_after_receipt(&mut self) {
        let guard = self
            .elsewhere
            .as_mut()
            .and_then(|shell| shell.guarded.as_mut());
        if let Some(wait) = guard.and_then(|guard| guard.waiting.as_mut()) {
            wait.discard_parts = true;
        }
    }

    fn expects_guarded_result(&self, report: &Message) -> bool {
        let Some(shell) = &self.elsewhere else {
            return false;
        };
        if shell.hooks_arrived().is_none() {
            return false;
        }
        let kind = report.body.split(';').nth(2);
        match self.stage {
            Stage::Starting => kind == Some("ready"),
            Stage::Typing => {
                let answered =
                    matches!(&shell.attention, Attention::Asked(question) if question.is_answered);
                answered && kind == Some("answered")
            }
            Stage::Submitted(_) | Stage::Running(_) if self.adapter.has_waiting_lines() => {
                kind == Some("part")
            }
            Stage::Submitted(_) | Stage::Running(_) if self.waits_for_guarded_prompt() => {
                kind == Some("ready")
            }
            Stage::Submitted(_) | Stage::Running(_) => matches!(kind, Some("ready" | "unfinished")),
            Stage::Ended(_) => false,
        }
    }

    fn is_empty_enter_waiting_for_echo(&self) -> bool {
        let Stage::Submitted(submission) = &self.stage else {
            return false;
        };
        let is_empty_enter =
            submission.origin == CommandOrigin::Person && submission.command.text.is_empty();
        let waits_for_line_break = self.adapter.echo_end() != EchoEnd::AtEnteredMessage;
        is_empty_enter && waits_for_line_break && self.echo.is_hiding()
    }

    pub fn takes_commands(&self) -> bool {
        self.elsewhere
            .as_ref()
            .is_none_or(ShellElsewhere::is_listening)
    }

    pub fn attention_ends(&self) -> Option<Instant> {
        let shell = self.elsewhere.as_ref()?;
        let deadline = shell.guarded.as_ref().and_then(GuardedPrompt::deadline);
        deadline.or_else(|| shell.attention.until())
    }

    pub fn history_elsewhere(&self) -> Option<String> {
        match &self.identity.location {
            ShellLocation::ThisComputer => self.history_of_other_user_here(),
            ShellLocation::Distribution(name) => Some(history_names::of_distribution(name)),
            ShellLocation::Server(server) => Some(history_names::of_server(server)),
        }
    }

    fn history_of_other_user_here(&self) -> Option<String> {
        let is_switched_user = self.identity.is_switched_user;
        is_switched_user.then(|| history_names::OF_THIS_COMPUTER.into())
    }

    pub fn hold_while_asking(&mut self, bytes: Vec<u8>) -> Vec<u8> {
        let attention = self.elsewhere.as_mut().map(|shell| &mut shell.attention);
        let Some(Attention::Asked(question)) = attention else {
            return bytes;
        };
        question.held_output.extend(bytes);
        Vec::new()
    }

    fn folder_to_open(&self) -> Option<PathBuf> {
        if self.identity.location.server().is_some() {
            return Some(self.start_folder.clone());
        }
        linux_folder(&self.start_folder)
    }

    pub fn know_place_elsewhere(&mut self) {
        let folder = short_folder_elsewhere(&self.facts.folder, &self.facts.home);
        self.facts.shown_folder = Some(ShownFolder::new(&folder));
        let place = self.project_elsewhere();
        self.facts.place = place.keeping_the_refusal_of(&self.facts.place);
    }

    pub fn renew_names_elsewhere(&mut self) {
        if let Some(names) = self.elsewhere.as_ref().map(|shell| shell.names.all()) {
            self.know_names(names);
        }
    }

    fn project_elsewhere(&self) -> ProjectFacts {
        let working_copy = self
            .elsewhere
            .as_ref()
            .map(|shell| shell.working_copy.clone());
        ProjectFacts::elsewhere(&PlaceElsewhere {
            folder: &self.facts.folder,
            home: &self.facts.home,
            working_copy: working_copy.unwrap_or_default(),
        })
    }

    pub fn look_elsewhere_for_completions(&mut self, typed: TypedText) {
        let before_cursor = typed.before_cursor();
        let Some(number) = self.completing.ask_after_tab(typed) else {
            return;
        };
        if let Some(found) = self.completions_known_here(&before_cursor) {
            self.open_menu(number, |_| found);
            return;
        }
        if let Some(shell) = &mut self.elsewhere {
            shell.wanted_completions = Some(number);
        }
    }

    fn completions_known_here(&self, before_cursor: &str) -> Option<FoundCompletions> {
        let git_commands = self.completing.git_commands();
        let from_git =
            GitCompletions::from_list(&git_commands).complete_without_branches(before_cursor);
        from_git.or_else(|| {
            let names = self.elsewhere.as_ref()?.names.all();
            remote_files::from_names(before_cursor, &names.commands)
        })
    }

    fn next_question(&mut self, choices: ShellChoices) -> Option<Vec<u8>> {
        let question = self
            .question_about_setting(choices)
            .or_else(|| self.question_about_completions())
            .or_else(|| self.question_about_changes())?;
        let echoed_line = self.echo.echoed_line(&question.typed);
        self.elsewhere
            .as_mut()?
            .wait_for_answer(question.subject, echoed_line);
        Some(question.typed)
    }

    fn question_about_setting(&mut self, choices: ShellChoices) -> Option<NextQuestion> {
        let shell = self.elsewhere.as_mut()?;
        let change = MarkerChange {
            marker: shell.note_changed_marker(choices)?,
            number: shell.next_question_number(),
        };
        Some(NextQuestion {
            subject: Subject::Setting,
            typed: self.adapter.ask(&Question::SwitchMarker(change))?,
        })
    }

    fn question_about_completions(&mut self) -> Option<NextQuestion> {
        let shell = self.elsewhere.as_mut()?;
        let completions = shell.wanted_completions.take()?;
        let text = self.completing.typed_for(completions)?;
        let question = CompletionQuestion {
            number: shell.next_question_number(),
            text: &text.text,
            cursor: text.cursor,
        };
        Some(NextQuestion {
            subject: Subject::Completions(completions),
            typed: self.adapter.ask_for_completions(question)?,
        })
    }

    pub fn want_changes_elsewhere(&mut self, repository: PathBuf) {
        let Some(shell) = &mut self.elsewhere else {
            return;
        };
        if shell.slow_repositories.contains(&repository) {
            self.know_changes(repository, FoundChanges::Unknown);
            return;
        }
        shell.wanted_changes = Some(repository);
    }

    fn question_about_changes(&mut self) -> Option<NextQuestion> {
        let shell = self.elsewhere.as_mut()?;
        let repository = shell.wanted_changes.take()?;
        let number = shell.next_question_number();
        Some(NextQuestion {
            subject: Subject::Changes { repository },
            typed: self.adapter.ask(&Question::ReadChanges { number })?,
        })
    }

    fn take_names(&mut self, message: &Message) {
        let Some(shell) = &mut self.elsewhere else {
            return;
        };
        let is_complete = NamesPart::read(message).is_some_and(|part| shell.names.add(part));
        if is_complete {
            let names = shell.names.all();
            self.know_names(names);
        }
    }

    fn take_answer_elsewhere(&mut self, message: &Message) {
        let Some(answer) = ShellAnswer::read(message) else {
            return;
        };
        let answered = self
            .elsewhere
            .as_mut()
            .and_then(|shell| shell.note_answer(answer.number));
        match answered {
            Some(Subject::Completions(completions)) => self.open_menu(completions, |typed| {
                remote_files::from_files(&typed.before_cursor(), answer.words)
            }),
            Some(Subject::Changes { repository }) => {
                self.know_changes(repository, FoundChanges::in_answer(&answer.words));
            }
            Some(Subject::Setting) | None => {}
        }
    }
}

impl PaneSession {
    pub(super) fn take_message_from_elsewhere(&mut self, message: &Message) {
        let level = self.levels.current_mut();
        let Some(shell) = &mut level.elsewhere else {
            return;
        };
        if !shell.has_announced_itself() {
            self.take_announcement(message);
            return;
        }
        let guarded = shell.guarded.is_some();
        let shared = matches!(
            message.kind.as_str(),
            "early" | "place" | "names" | "answer"
        );
        let needs_receipt = guarded && !shared;
        if needs_receipt {
            self.take_guarded_message(message);
            self.note_change();
            return;
        }
        match message.kind.as_str() {
            "early" if shell.arrival == Arrival::ReceivingHooks => self.hooks_have_arrived(message),
            "place" => shell.working_copy = ReportedWorkingCopy::read(message),
            "ready" => self.shell_elsewhere_is_ready(message),
            "listening" => self.shell_listens(),
            "names" => level.take_names(message),
            "answer" => {
                level.take_answer_elsewhere(message);
                self.report_place();
                self.redraw_prompt();
            }
            "entered" => level.echo.entered(Instant::now()),
            "running" => self.shell_is_running(),
            "unfinished" => self.shell_is_unfinished(),
            "typed" if !level.lies_above_another_shell() => self.type_again(message),
            _ => {}
        }
        self.note_change();
    }

    fn take_guarded_message(&mut self, message: &Message) {
        match message.kind.as_str() {
            "plain" => self.abandon_guarded_input(),
            "on-error" => self.expect_aborted_eval(message),
            "confirmed" => self.confirm_guarded_request(message),
            "expect" => self.expect_guarded_result(message),
            _ => {}
        }
    }

    fn confirm_guarded_request(&mut self, message: &Message) {
        let level = self.levels.current_mut();
        let guard = level
            .elsewhere
            .as_mut()
            .and_then(|shell| shell.guarded.as_mut());
        let Some(wait) = guard.and_then(GuardedPrompt::confirm) else {
            return;
        };
        if wait.discard_parts {
            self.discard_guarded_parts();
            return;
        }
        self.finish_guarded_request(message);
    }

    fn expect_guarded_result(&mut self, message: &Message) {
        let level = self.levels.current_mut();
        if !level.expects_guarded_result(message) {
            return;
        }
        let Some(shell) = &mut level.elsewhere else {
            return;
        };
        let Some(guard) = &mut shell.guarded else {
            return;
        };
        let Some(confirmed) = guard.expect(message, shell.patience.for_answers) else {
            return;
        };
        if let Some(token) = message.body.split(';').nth(1) {
            self.shell.expect_prompt(token, confirmed);
        }
    }

    fn expect_aborted_eval(&mut self, message: &Message) {
        let Some((number, token)) = message.body.split_once(';') else {
            return;
        };
        let level = self.levels.current();
        let running = matches!(level.stage, Stage::Submitted(_) | Stage::Running(_));
        let evaluating = running && !level.waits_for_guarded_prompt();
        let guard = level
            .elsewhere
            .as_ref()
            .and_then(|shell| shell.guarded.as_ref());
        let valid = evaluating && guard.is_some_and(|guard| guard.accepts(number, token));
        if !valid {
            return;
        }
        let fallback = Message {
            secret: message.secret.clone(),
            kind: "plain".into(),
            body: String::new(),
        };
        self.shell.expect_prompt(token, fallback);
    }

    fn abandon_guarded_input(&mut self) {
        self.forget_waiting_input();
        self.go_on_with_plain_shell();
    }

    fn discard_guarded_parts(&mut self) {
        let level = self.levels.current_mut();
        level.adapter.forget_waiting_lines();
        let discard = cancel_busybox_parts();
        level.echo.line_sent(&discard);
        if let Some(shell) = &mut level.elsewhere {
            shell.expect_guarded_prompt();
        }
        self.shell.write(discard);
    }

    fn finish_guarded_request(&mut self, message: &Message) {
        let level = self.levels.current_mut();
        level.echo.stop_hiding(Instant::now());
        let (kind, body) = message.body.split_once(';').unwrap_or((&message.body, ""));
        match kind {
            "part" => {
                self.sends_next_lines();
                return;
            }
            "unfinished" => {
                let text = level.stage.command_text().unwrap_or_default();
                let output = level.echo.release();
                self.show_output(&output);
                self.continue_typing(text);
            }
            "ready" => {
                let result = Message {
                    secret: message.secret.clone(),
                    kind: kind.into(),
                    body: body.into(),
                };
                self.shell_elsewhere_is_ready(&result);
            }
            "answered" => {}
            _ => return,
        }
        self.shell_listens();
    }

    fn take_announcement(&mut self, message: &Message) {
        let is_announcement = message.kind == "there";
        let announcement = Announcement::read(message).filter(|_| is_announcement);
        let announcement = announcement.filter(|start| start.login_shell != LoginShell::BusyBox);
        let Some(announcement) = announcement else {
            return;
        };
        self.shell
            .accept_instead(&message.secret, announcement.secret.clone());
        let level = self.levels.current_mut();
        level.identity.secret = announcement.secret;
        level.identity.user = PromptUser::at_home(announcement.user);
        level.facts.home.clone_from(&announcement.home);
        let login_shell = announcement.login_shell;
        level.use_adapter(adapter_elsewhere(login_shell, announcement.home));
        if !login_shell.has_hooks() {
            self.become_plain();
        }
        if let Err(error) = self.type_hooks(login_shell) {
            log::warn!("the files for a shell elsewhere could not be read: {error}");
            self.shell.stop();
        }
    }

    pub(super) fn type_hooks(&mut self, login_shell: LoginShell) -> io::Result<()> {
        let scripts = self.setup.places.bundled.shell_scripts();
        let choices = self.setup.options.choices;
        let level = self.levels.current_mut();
        let typed = Hooks {
            scripts: &scripts,
            login_shell,
            folder: level.folder_to_open().as_deref(),
            choices,
        }
        .typed()?;
        if let Some(shell) = &mut level.elsewhere {
            shell.guarded = (login_shell == LoginShell::BusyBox).then(GuardedPrompt::default);
            shell.arrival = Arrival::ReceivingHooks;
            shell.markers = choices.markers();
        }
        self.shell.write(typed);
        Ok(())
    }

    fn hooks_have_arrived(&mut self, message: &Message) {
        if self.levels.current().lies_above_another_shell() {
            self.hooks_of_further_shell_have_arrived(message);
            return;
        }
        let early_text = message.values().concat();
        let level = self.levels.current_mut();
        if level.has_become_plain {
            self.begin_plain_session(&early_text);
            return;
        }
        if let Some(shell) = &mut level.elsewhere {
            shell.note_arrived_hooks();
        }
        let early_input = HeldInput::from_early_text(&early_text);
        self.held_input.splice(0..0, early_input);
    }

    fn hooks_of_further_shell_have_arrived(&mut self, message: &Message) {
        let commands_stay_in_level = self.levels.only_current_reads_encoded_commands();
        let level = self.levels.current_mut();
        if level.has_become_plain {
            self.go_on_with_plain_shell();
            return;
        }
        let is_starting = matches!(level.stage, Stage::Starting);
        let may_be_offered = is_starting && commands_stay_in_level;
        if let Some(shell) = &mut level.elsewhere {
            shell.note_arrived_hooks();
            shell.early_text = may_be_offered.then(|| EarlyText::in_message(message));
        }
    }

    fn begin_plain_session(&mut self, early_text: &str) {
        let level = self.levels.current_mut();
        self.shell.stop_accepting(&level.identity.secret);
        level.elsewhere = None;
        level.stage = Stage::Typing;
        self.shell.write(with_enter_keys(early_text));
        self.report_activity();
        self.release_held_input();
    }

    fn become_plain(&mut self) {
        let level = self.levels.current_mut();
        level.fish = None;
        level.has_become_plain = true;
        self.events
            .send(PaneEvent::CommandLineChanged(CommandLineKind::Plain));
        self.note_change();
    }

    pub(super) fn starts_plainly_instead(&mut self, status: ExitStatus) -> bool {
        let level = self.levels.current_mut();
        let never_announced = level
            .elsewhere
            .as_ref()
            .is_some_and(|shell| !shell.has_announced_itself());
        if !never_announced || status.is_success() {
            return false;
        }
        self.become_plain();
        self.start_shell();
        self.release_held_input();
        true
    }

    fn shell_elsewhere_is_ready(&mut self, message: &Message) {
        let level = self.levels.current_mut();
        if level.is_empty_enter_waiting_for_echo() {
            level.echo.entered(Instant::now());
        }
        self.shell_is_ready(ready_shell(message));
        let level = self.levels.current_mut();
        let is_at_prompt = matches!(level.stage, Stage::Typing);
        if let Some(shell) = level.elsewhere.as_mut().filter(|_| is_at_prompt) {
            shell.expect_names();
        }
    }

    fn shell_listens(&mut self) {
        if self.goes_on_at_prompt() {
            return;
        }
        let level = self.levels.current_mut();
        let is_at_prompt = matches!(level.stage, Stage::Typing) && !level.echo.is_discarding();
        let is_free = |shell: &&mut ShellElsewhere| is_at_prompt && !shell.is_waiting_for_answer();
        let Some(shell) = level.elsewhere.as_mut().filter(is_free) else {
            return;
        };
        let held_output = shell.turn_to(Attention::Listening);
        self.show_output(&held_output);
        self.go_on_asking();
    }

    fn goes_on_at_prompt(&mut self) -> bool {
        let level = self.levels.current();
        let is_between_lines = level.stage.is_running() && !level.echo.is_hiding();
        is_between_lines && self.sends_next_lines()
    }

    pub(super) fn go_on_asking(&mut self) {
        let choices = self.setup.options.choices;
        let level = self.levels.current_mut();
        let is_at_prompt = matches!(level.stage, Stage::Typing);
        if !is_at_prompt || !level.takes_commands() {
            return;
        }
        if let Some(question) = level.next_question(choices) {
            self.shell.write(question);
            return;
        }
        if let Some(submission) = self.view.waiting_submission.take() {
            self.send_to_shell(submission);
        }
    }

    pub(super) fn leave_prompt_elsewhere(&mut self) {
        let level = self.levels.current_mut();
        let Some(shell) = &mut level.elsewhere else {
            return;
        };
        let held_output = shell.turn_to(Attention::Away);
        self.show_output(&held_output);
    }

    pub(super) fn go_on_without_answer(&mut self, now: Instant) {
        let level = self.levels.current_mut();
        let is_over = level.attention_ends().is_some_and(|end| end <= now);
        let Some(shell) = level.elsewhere.as_mut().filter(|_| is_over) else {
            return;
        };
        let waiting_for_receipt = shell
            .guarded
            .as_ref()
            .is_some_and(|guard| guard.deadline().is_some());
        let question_timed_out =
            shell.guarded.is_some() && matches!(shell.attention, Attention::Asked(_));
        let lost_sync = waiting_for_receipt || question_timed_out;
        if lost_sync {
            self.abandon_guarded_input();
            return;
        }
        if matches!(shell.attention, Attention::Submitted { .. }) {
            level.echo.stop_hiding(now);
            self.begin_running();
            return;
        }
        shell.note_slow_repository();
        let held_output = shell.turn_to(Attention::Listening);
        self.show_output(&held_output);
        self.go_on_asking();
    }
}

pub(super) fn with_enter_keys(text: &str) -> String {
    text.replace(LINE_BREAK, ENTER)
}
