use std::path::{Path, PathBuf};
use std::time::Instant;

use super::conversations::AgentProgram;
use super::conversations::hook_reports::{ConversationReport, HookReports};
use super::programs::ProgramSource;
use super::tracked_pane::{FoundAgent, Search};
use super::tracker::TrackedWorktree;
use crate::contract::events::AgentWorktree;
use crate::contract::shells::Platform;
use crate::network_paths::UntrustedPath;
use crate::project::ProjectFacts;

pub(super) struct WorktreeReports {
    reports: HookReports,
    home: PathBuf,
}

#[derive(Default)]
pub(super) struct WorktreeDisplay {
    reading: Option<Reading>,
}

struct Reading {
    report: ConversationReport,
    shell: ShellPlace,
    display: Option<AgentWorktree>,
}

#[derive(PartialEq)]
struct ShellPlace {
    folder: PathBuf,
    command_started: Option<Instant>,
}

impl WorktreeReports {
    pub(super) fn new(reports: PathBuf, home: PathBuf) -> Self {
        Self {
            reports: HookReports::in_folder(reports),
            home,
        }
    }

    pub(super) fn place_of(&self, folder: &Path, shell: &Path) -> Option<AgentWorktree> {
        read_display(folder, shell, &self.home)
    }

    fn is_current(&self, report: &ConversationReport, programs: &dyn ProgramSource) -> bool {
        let is_still_running =
            programs.second_of_start(report.program) == Some(report.program_started);
        is_still_running && self.reports.still_reports_folder(report)
    }
}

impl WorktreeDisplay {
    pub(super) fn keep_while_in(
        &mut self,
        folder: Option<&Path>,
        command_started: Option<Instant>,
    ) {
        self.reading = self.reading.take().filter(|reading| {
            let shell = &reading.shell;
            folder == Some(shell.folder.as_path()) && command_started == shell.command_started
        });
    }

    pub(super) fn read(&mut self, reports: Option<&WorktreeReports>, sight: WorktreeSight<'_>) {
        let earlier = self.reading.take();
        self.reading = reports.and_then(|reports| read_current(reports, sight, earlier));
    }

    pub(super) fn is_current(
        &self,
        reports: &WorktreeReports,
        programs: &dyn ProgramSource,
    ) -> bool {
        self.reading
            .as_ref()
            .is_some_and(|reading| reports.is_current(&reading.report, programs))
    }

    pub(super) fn display(&self) -> Option<TrackedWorktree> {
        let reading = self.reading.as_ref()?;
        Some(TrackedWorktree {
            place: reading.display.clone()?,
            program: reading.report.program,
            program_started: reading.report.program_started,
            command_started: reading.shell.command_started,
        })
    }
}

pub(super) struct WorktreeSight<'pass> {
    pub(super) folder: Option<&'pass Path>,
    pub(super) found: Option<&'pass FoundAgent>,
    pub(super) search: &'pass Search<'pass>,
}

fn read_current(
    reports: &WorktreeReports,
    sight: WorktreeSight<'_>,
    earlier: Option<Reading>,
) -> Option<Reading> {
    let found = sight.found?;
    let shell = ShellPlace {
        folder: sight.folder?.into(),
        command_started: sight.search.facts.command.running_since,
    };
    let program = AgentProgram {
        agent: &found.agent.id,
        program: found.program(),
        login: None,
    };
    let report = reports.reports.report_of(&program)?;
    let folder = report.folder.as_deref()?;
    let is_same_place =
        |reading: &Reading| reading.shell == shell && report.has_same_folder_as(&reading.report);
    if let Some(reading) = earlier.filter(is_same_place) {
        return Some(reading);
    }
    let display = reports.place_of(folder, &shell.folder);
    reports
        .is_current(&report, sight.search.programs)
        .then_some(Reading {
            report,
            shell,
            display,
        })
}

fn read_display(folder: &Path, shell: &Path, home: &Path) -> Option<AgentWorktree> {
    let untrusted = UntrustedPath {
        path: folder,
        current_folder: Some(shell),
    };
    let is_allowed = folder.is_absolute() && untrusted.may_be_looked_up(Platform::current());
    if !is_allowed || !folder.is_dir() {
        return None;
    }
    let facts = ProjectFacts::read(folder, home);
    if facts.refusal.is_some() {
        return None;
    }
    let worktree = facts
        .place
        .as_ref()
        .and_then(|place| place.worktree.clone());
    Some(AgentWorktree {
        name: worktree.or(facts.project)?,
        repository: facts.place,
    })
}
