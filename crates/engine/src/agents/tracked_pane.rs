use std::sync::Arc;
use std::time::Instant;

use super::pane_watch::{PaneWatch, was_control_c_just_pressed};
use super::programs::ProgramSource;
use super::rules::RuleLibrary;
use crate::contract::activity::FinishedCommand;
use crate::contract::agents::{AgentDescription, AgentReport, PaneFacts};

pub(super) struct Scene<'a> {
    pub(super) library: &'a RuleLibrary,
    pub(super) must_read_again: bool,
    pub(super) now: Instant,
}

pub(super) struct NewReport {
    pub(super) report: Option<AgentReport>,
    pub(super) has_new_status: bool,
}

#[derive(Default)]
pub(super) struct TrackedPane {
    watch: Option<PaneWatch>,
    last_report: Option<AgentReport>,
    agent_last_seen: Option<Instant>,
    finished_command: Option<FinishedCommand>,
}

impl TrackedPane {
    pub(super) fn check_command(&mut self, facts: &PaneFacts, now: Instant) {
        self.watch = self
            .watch
            .take()
            .and_then(|watch| watch.after_command_facts(facts, now));
    }

    pub(super) fn check_agent(&mut self, found: Option<FoundAgent>, search: &Search<'_>) {
        let watch_before = self.watch.take();
        let Some(found) = found else {
            self.watch = watch_before.and_then(PaneWatch::after_missed_pass);
            return;
        };
        self.agent_last_seen = Some(search.now);
        let same_agent = watch_before
            .filter(|watch| watch.is_watching(&found.agent))
            .map(|watch| watch.after_finding_program(found.program, search.programs));
        let watch = same_agent.unwrap_or_else(|| PaneWatch::starting(found, search));
        self.watch = Some(watch);
    }

    pub(super) fn update(&mut self, facts: &PaneFacts, scene: &Scene<'_>) -> Option<NewReport> {
        if let Some(watch) = &mut self.watch {
            watch.update(facts, scene);
        }
        let report = self.watch.as_ref().map(|watch| watch.report(facts));
        if report == self.last_report {
            return None;
        }
        let status_of = |report: &Option<AgentReport>| report.as_ref().map(|report| report.status);
        let has_new_status = status_of(&report) != status_of(&self.last_report);
        self.last_report.clone_from(&report);
        Some(NewReport {
            report,
            has_new_status,
        })
    }

    pub(super) fn note_finished_command(&mut self, finished: FinishedCommand) {
        self.finished_command = Some(finished);
    }

    pub(super) fn take_command_to_tell_about(
        &mut self,
        facts: &PaneFacts,
        now: Instant,
    ) -> Option<FinishedCommand> {
        let finished = self.finished_command.take()?;
        let is_known_already =
            was_control_c_just_pressed(facts, now) || self.had_agent_during(&finished, now);
        (!is_known_already).then_some(finished)
    }

    fn had_agent_during(&self, finished: &FinishedCommand, now: Instant) -> bool {
        self.agent_last_seen
            .is_some_and(|seen| now.saturating_duration_since(seen) <= finished.duration)
    }

    pub(super) fn next_update(&self, facts: &PaneFacts) -> Option<Instant> {
        self.watch.as_ref()?.next_update(facts)
    }
}

pub(super) struct FoundAgent {
    pub(super) agent: Arc<AgentDescription>,
    pub(super) program: u32,
}

pub(super) struct Search<'a> {
    pub(super) programs: &'a dyn ProgramSource,
    pub(super) facts: &'a PaneFacts,
    pub(super) now: Instant,
}
