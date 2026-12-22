use std::sync::Arc;
use std::time::Instant;

use super::pane_watch::PaneWatch;
use super::rules::RuleLibrary;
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
}

impl TrackedPane {
    pub(super) fn check_command(&mut self, facts: &PaneFacts, now: Instant) {
        self.watch = self
            .watch
            .take()
            .and_then(|watch| watch.after_command_facts(facts, now));
    }

    pub(super) fn check_agent(&mut self, found: FoundAgent<'_>) {
        let watch_before = self.watch.take();
        let Some(agent) = found.agent else {
            self.watch = watch_before.and_then(PaneWatch::after_missed_pass);
            return;
        };
        let same_agent = watch_before
            .filter(|watch| watch.is_watching(&agent))
            .map(PaneWatch::after_finding_program);
        let watch =
            same_agent.unwrap_or_else(|| PaneWatch::starting(agent, found.facts, found.now));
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

    pub(super) fn next_update(&self, facts: &PaneFacts) -> Option<Instant> {
        self.watch.as_ref()?.next_update(facts)
    }
}

pub(super) struct FoundAgent<'a> {
    pub(super) agent: Option<Arc<AgentDescription>>,
    pub(super) facts: &'a PaneFacts,
    pub(super) now: Instant,
}
