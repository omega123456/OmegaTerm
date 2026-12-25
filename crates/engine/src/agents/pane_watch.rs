use std::sync::Arc;
use std::time::{Duration, Instant};

use super::current_action;
use super::programs::{FollowedProgram, ProgramSource};
use super::screen_schedule::ScreenSchedule;
use super::status_history::{ReadingContext, StatusHistory, WorkEnding};
use super::tracked_pane::{FoundAgent, Scene, Search};
use crate::contract::activity::ExitStatus;
use crate::contract::agents::{
    AgentDescription, AgentReport, AgentStatus, PaneFacts, ScreenFacts, ScreenText,
};

const TIME_TO_REACT_TO_INTERRUPTION: Duration = Duration::from_secs(2);
const TIME_TO_END_AFTER_CONTROL_C: Duration = Duration::from_secs(5);
const PASSES_BEFORE_LEAVING: u8 = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Presence {
    Running { missed_passes: u8 },
    Ended,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ProgramEnding {
    Succeeded,
    Failed,
    StoppedByPerson,
    Unknown,
}

impl ProgramEnding {
    const fn with_status(exit_status: Option<ExitStatus>) -> Self {
        match exit_status {
            Some(ExitStatus::SUCCESS) => Self::Succeeded,
            Some(_) => Self::Failed,
            None => Self::Unknown,
        }
    }

    const fn after_control_c(self) -> Self {
        match self {
            Self::Failed => Self::StoppedByPerson,
            _ => self,
        }
    }

    const fn status_to_keep(self) -> Option<AgentStatus> {
        match self {
            Self::Succeeded => None,
            Self::Failed => Some(AgentStatus::Failed),
            Self::StoppedByPerson | Self::Unknown => Some(AgentStatus::Stopped),
        }
    }
}

#[derive(Debug)]
struct WatchedProgram {
    id: u32,
    followed: Option<Box<dyn FollowedProgram>>,
}

impl WatchedProgram {
    fn new(id: u32, programs: &dyn ProgramSource) -> Self {
        Self {
            id,
            followed: programs.follow(id),
        }
    }

    fn exit_status(&self) -> Option<ExitStatus> {
        self.followed.as_ref()?.exit_status()
    }
}

#[derive(Debug)]
struct SeenScreen {
    text: Arc<ScreenText>,
    title: String,
    progress_code: String,
    still_since: Instant,
    was_read_with_older_rules: bool,
}

impl SeenScreen {
    fn shows_same(&self, facts: &ScreenFacts) -> bool {
        !self.was_read_with_older_rules
            && self.has_same_text(facts)
            && self.title == facts.title
            && self.progress_code == facts.progress_code
    }

    fn has_same_text(&self, facts: &ScreenFacts) -> bool {
        Arc::ptr_eq(&self.text, &facts.live_bottom) || self.text == facts.live_bottom
    }
}

#[derive(Debug)]
pub(super) struct PaneWatch {
    agent: Arc<AgentDescription>,
    program: WatchedProgram,
    command_started: Option<Instant>,
    presence: Presence,
    schedule: ScreenSchedule,
    seen_screen: Option<SeenScreen>,
    history: StatusHistory,
}

impl PaneWatch {
    pub(super) fn starting(found: &FoundAgent, search: &Search<'_>) -> Self {
        let now = search.now;
        Self {
            agent: Arc::clone(&found.agent),
            program: WatchedProgram::new(found.program().id, search.programs),
            command_started: search.facts.command.running_since,
            presence: Presence::Running { missed_passes: 0 },
            schedule: ScreenSchedule::starting(now),
            seen_screen: None,
            history: StatusHistory::starting(now),
        }
    }

    pub(super) fn is_watching(&self, agent: &AgentDescription) -> bool {
        self.agent.id == agent.id && self.is_program_running()
    }

    const fn is_program_running(&self) -> bool {
        matches!(self.presence, Presence::Running { .. })
    }

    pub(super) fn after_finding_program(self, id: u32, programs: &dyn ProgramSource) -> Self {
        let is_new_program = self.program.id != id;
        let program = match is_new_program {
            true => WatchedProgram::new(id, programs),
            false => self.program,
        };
        Self {
            presence: Presence::Running { missed_passes: 0 },
            program,
            ..self
        }
    }

    pub(super) fn after_missed_pass(self) -> Option<Self> {
        let Presence::Running { missed_passes } = self.presence else {
            return Some(self);
        };
        let missed_passes = missed_passes + 1;
        let is_gone = missed_passes >= PASSES_BEFORE_LEAVING;
        (!is_gone).then_some(Self {
            presence: Presence::Running { missed_passes },
            ..self
        })
    }

    pub(super) fn after_command_facts(self, facts: &PaneFacts, now: Instant) -> Option<Self> {
        let has_next_command = facts.command.running_since.is_some();
        if !self.is_program_running() {
            return (!has_next_command).then_some(self);
        }
        if self.is_command_still_running(facts) {
            return Some(self);
        }
        if has_next_command {
            return None;
        }
        let status = self.ending(facts, now).status_to_keep()?;
        Some(self.after_ending(status, now))
    }

    fn ending(&self, facts: &PaneFacts, now: Instant) -> ProgramEnding {
        let status_from_shell = facts.command.last_exit_status;
        let exit_status = status_from_shell.or_else(|| self.program.exit_status());
        let ending = ProgramEnding::with_status(exit_status);
        if was_control_c_just_pressed(facts, now) {
            return ending.after_control_c();
        }
        ending
    }

    fn is_command_still_running(&self, facts: &PaneFacts) -> bool {
        self.command_started == facts.command.running_since && has_something_running(facts)
    }

    fn after_ending(self, status: AgentStatus, now: Instant) -> Self {
        Self {
            presence: Presence::Ended,
            history: self.history.after_program_ended(status, now),
            ..self
        }
    }

    fn read_again(&mut self, now: Instant) {
        self.schedule = ScreenSchedule::starting(now);
        if let Some(seen) = &mut self.seen_screen {
            seen.was_read_with_older_rules = true;
        }
    }

    pub(super) fn update(&mut self, facts: &PaneFacts, scene: &Scene<'_>) {
        if !self.is_program_running() {
            return;
        }
        let now = scene.now;
        if scene.must_read_again {
            self.read_again(now);
        }
        let last_output = facts.screen.last_output;
        self.schedule = self.schedule.after_output(last_output, now);
        let is_reading_due = self
            .schedule
            .next_reading(last_output)
            .is_some_and(|due| due <= now);
        if is_reading_due {
            self.look_at_screen(facts, scene);
            self.schedule = self.schedule.after_reading(last_output, now);
        }
        self.notice_the_passing_of_time(facts, now);
    }

    fn look_at_screen(&mut self, facts: &PaneFacts, scene: &Scene<'_>) {
        let has_seen_it = self
            .seen_screen
            .as_ref()
            .is_some_and(|seen| seen.shows_same(&facts.screen));
        if has_seen_it {
            return;
        }
        self.remember_screen(&facts.screen, scene.now);
        self.read_screen(facts, scene);
    }

    fn remember_screen(&mut self, screen: &ScreenFacts, now: Instant) {
        let unchanged_since = self
            .seen_screen
            .as_ref()
            .filter(|seen| seen.has_same_text(screen))
            .map(|seen| seen.still_since);
        if unchanged_since.is_none() {
            self.history = self.history.after_screen_change(now);
        }
        self.seen_screen = Some(SeenScreen {
            text: Arc::clone(&screen.live_bottom),
            title: screen.title.clone(),
            progress_code: screen.progress_code.clone(),
            still_since: unchanged_since.unwrap_or(now),
            was_read_with_older_rules: false,
        });
    }

    fn read_screen(&mut self, facts: &PaneFacts, scene: &Scene<'_>) {
        let Some(rules) = scene.library.rules_for(&self.agent.id) else {
            return;
        };
        let now = scene.now;
        let context = ReadingContext {
            can_recognise_idle: rules.can_recognise_idle(),
            ending: work_ending(facts, now),
            now,
        };
        self.history = self
            .history
            .after_reading(rules.read(&facts.screen), &context);
    }

    fn notice_the_passing_of_time(&mut self, facts: &PaneFacts, now: Instant) {
        if facts.visibility.can_person_see_it() {
            self.history = self.history.after_being_seen(now);
        }
        if let Some(seen) = &self.seen_screen {
            self.history = self.history.after_standing_still(seen.still_since, now);
        }
    }

    pub(super) fn next_update(&self, facts: &PaneFacts) -> Option<Instant> {
        if !self.is_program_running() {
            return None;
        }
        let next_reading = self.schedule.next_reading(facts.screen.last_output);
        let may_be_waiting_from = self
            .seen_screen
            .as_ref()
            .and_then(|seen| self.history.may_be_waiting_from(seen.still_since));
        [next_reading, may_be_waiting_from]
            .into_iter()
            .flatten()
            .min()
    }

    pub(super) fn report(&self, facts: &PaneFacts) -> AgentReport {
        let live_screen = self.is_program_running().then_some(&facts.screen);
        AgentReport {
            agent: Arc::clone(&self.agent),
            status: self.history.status(),
            status_since: self.history.since(),
            current_action: live_screen
                .and_then(|screen| current_action::from_title(&screen.title)),
            percentage: live_screen
                .and_then(|screen| screen.progress.as_ref())
                .and_then(|progress| progress.percentage),
        }
    }
}

pub(super) fn has_something_running(facts: &PaneFacts) -> bool {
    let processes = &facts.processes;
    let has_foreground_program =
        processes.foreground_group.is_some() && processes.foreground_group != processes.shell;
    facts.command.running_since.is_some() || has_foreground_program
}

pub(super) fn was_control_c_just_pressed(facts: &PaneFacts, now: Instant) -> bool {
    facts.last_control_c.is_some_and(|pressed| {
        now.saturating_duration_since(pressed) <= TIME_TO_END_AFTER_CONTROL_C
    })
}

fn work_ending(facts: &PaneFacts, now: Instant) -> WorkEnding {
    let became_idle = facts.screen.last_output.unwrap_or(now);
    let was_interrupted = facts.last_interrupt_key.is_some_and(|pressed| {
        became_idle.saturating_duration_since(pressed) <= TIME_TO_REACT_TO_INTERRUPTION
    });
    if was_interrupted {
        return WorkEnding::Interrupted;
    }
    if facts.visibility.can_person_see_it() {
        return WorkEnding::Seen;
    }
    WorkEnding::Unseen
}
