use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use super::catalogue::Catalogue;
use super::pane_watch::{PaneWatch, was_control_c_just_pressed};
use super::programs::{ProgramSource, RunningProgram};
use super::resumable::{AgentLogin, AgentSight, ResumableMemory};
use super::rules::RuleLibrary;
use super::session_view::ViewedFolder;
use super::tracker::TrackedWorktree;
use super::worktree_display::{WorktreeDisplay, WorktreeReports};
use crate::contract::activity::FinishedCommand;
use crate::contract::agents::{AgentDescription, AgentReport, PaneFacts};
use crate::contract::events::AgentWorktree;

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
    pub(super) resumable: ResumableMemory,
    pub(super) worktree: WorktreeDisplay,
    viewed_place: Option<TrackedWorktree>,
    agent_last_seen: Option<Instant>,
    finished_command: Option<FinishedCommand>,
}

impl TrackedPane {
    pub(super) fn check_command(&mut self, facts: &PaneFacts, now: Instant) {
        self.watch = self
            .watch
            .take()
            .and_then(|watch| watch.after_command_facts(facts, now));
        self.resumable.check_command(facts);
    }

    pub(super) fn look_at(&mut self, sight: &AgentSight<'_>) -> Option<AgentLogin> {
        self.check_agent(sight.found, &sight.search);
        self.resumable.check_agent(sight)
    }

    pub(super) fn show_viewed_place(&mut self, shell: Option<&Path>, reports: &WorktreeReports) {
        self.viewed_place = shell
            .and_then(|shell| self.place_of_viewed_session(shell, reports))
            .and_then(|place| self.resumable.tracked_at(place));
    }

    fn place_of_viewed_session(
        &self,
        shell: &Path,
        reports: &WorktreeReports,
    ) -> Option<AgentWorktree> {
        let place = match self.resumable.viewed_folder(shell) {
            ViewedFolder::OfTheShell => return None,
            ViewedFolder::OfTheSession(folder) => reports.place_of(&folder, shell),
            ViewedFolder::Unknown => None,
        };
        place.or_else(|| self.resumable.agent_without_place())
    }

    pub(super) fn displayed_worktree(&self) -> Option<TrackedWorktree> {
        self.viewed_place
            .clone()
            .or_else(|| self.worktree.display())
    }

    pub(super) fn worktree_is_current(
        &self,
        reports: &WorktreeReports,
        programs: &dyn ProgramSource,
    ) -> bool {
        self.viewed_place.as_ref().map_or_else(
            || self.worktree.is_current(reports, programs),
            |viewed| programs.second_of_start(viewed.program) == Some(viewed.program_started),
        )
    }

    fn check_agent(&mut self, found: Option<&FoundAgent>, search: &Search<'_>) {
        let watch_before = self.watch.take();
        let Some(found) = found else {
            self.watch = watch_before.and_then(PaneWatch::after_missed_pass);
            return;
        };
        self.agent_last_seen = Some(search.now);
        let same_agent = watch_before
            .filter(|watch| watch.is_watching(&found.agent))
            .map(|watch| watch.after_finding_program(found.program().id, search.programs));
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
    first_program: RunningProgram,
    further_programs: Vec<RunningProgram>,
}

impl FoundAgent {
    pub(super) fn among(programs: &[RunningProgram], catalogue: &Catalogue) -> Option<Self> {
        let agent = programs
            .iter()
            .find_map(|program| catalogue.agent_running_as(program))?;
        let mut own_programs = programs
            .iter()
            .filter(|program| catalogue.agent_running_as(program).as_ref() == Some(&agent))
            .cloned();
        Some(Self {
            first_program: own_programs.next()?,
            further_programs: own_programs.collect(),
            agent,
        })
    }

    pub(super) const fn program(&self) -> &RunningProgram {
        &self.first_program
    }

    pub(super) fn programs(&self) -> impl Iterator<Item = &RunningProgram> {
        [&self.first_program]
            .into_iter()
            .chain(&self.further_programs)
    }
}

pub(super) struct Search<'a> {
    pub(super) programs: &'a dyn ProgramSource,
    pub(super) facts: &'a PaneFacts,
    pub(super) running: &'a [RunningProgram],
    pub(super) now: Instant,
}
