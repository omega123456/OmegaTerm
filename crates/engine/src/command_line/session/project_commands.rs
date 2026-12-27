use std::path::{Path, PathBuf};

use super::PaneSession;
use super::levels::{LevelNumber, ShellLevel, ShellLocation};
use super::stages::Stage;
use crate::command_line::completions::TypedText;
use crate::command_line::outbox::FishMessage;
use crate::contract::events::Event;
use crate::contract::project_commands::{
    InsertProjectCommand, InsertRefusalReason, LaunchNotRunReason, ProjectCommandsEvent,
    UnavailableReason,
};
use crate::contract::shells::ShellId;
use crate::project_commands::safety::{folders_match, has_no_control_characters};
use crate::project_commands::tools::KnownTools;

#[derive(Clone, Debug)]
pub struct StrictFirstCommand {
    pub command: String,
    pub expected_folder: PathBuf,
}

#[derive(Clone, Debug)]
pub struct PaneProjectContext {
    pub shell: ShellId,
    pub folder: PathBuf,
    pub unavailable: Option<UnavailableReason>,
    pub has_draft: bool,
    pub known_tools: KnownTools,
}

impl ShellLevel {
    pub fn known_tool_folders(&self) -> KnownTools {
        match known_path_folders(self) {
            Some(folders) => KnownTools::from_folders(folders),
            None => KnownTools::unknown(),
        }
    }
}

#[cfg(unix)]
fn known_path_folders(level: &ShellLevel) -> Option<Vec<PathBuf>> {
    const SEARCH_PATH: &str = "PATH";
    let path = level.fish.as_ref()?.known_variable(SEARCH_PATH)?;
    Some(std::env::split_paths(path).collect())
}

#[cfg(windows)]
fn known_path_folders(level: &ShellLevel) -> Option<Vec<PathBuf>> {
    level.windows_names.reported_program_folders()
}

impl PaneSession {
    pub(super) fn project_commands_context(&mut self) -> PaneProjectContext {
        let unavailable = self.project_commands_unavailable();
        let shell = self.setup.shell.id.clone();
        let folder = self.levels.current().facts.folder.clone();
        let known_tools = self.levels.current().known_tool_folders();
        let has_draft = self.has_editable_draft();
        PaneProjectContext {
            shell,
            folder,
            unavailable,
            has_draft,
            known_tools,
        }
    }

    fn project_commands_unavailable(&self) -> Option<UnavailableReason> {
        if matches!(self.setup.shell.id, ShellId::Wsl(_)) {
            return Some(UnavailableReason::Wsl);
        }
        let level = self.levels.current();
        match level.identity.location {
            ShellLocation::Server(_) => Some(UnavailableReason::RemoteServer),
            ShellLocation::Distribution(_) => Some(UnavailableReason::Wsl),
            ShellLocation::ThisComputer => {
                let is_switched =
                    level.identity.is_switched_user || level.lies_above_another_shell();
                is_switched.then_some(UnavailableReason::SwitchedUser)
            }
        }
    }

    fn has_editable_draft(&mut self) -> bool {
        let level = self.levels.current_mut();
        if !matches!(level.stage, Stage::Typing) {
            return false;
        }
        let Some(fish) = level.fish.as_mut() else {
            return false;
        };
        if !fish.has_current_prompt() || !fish.is_settled() {
            return false;
        }
        !fish.is_command_line_empty()
    }

    pub(super) fn insert_project_command(&mut self, request: InsertProjectCommand) {
        if let Err(reason) = self.check_insert_allowed(&request) {
            self.send_project_command_event(ProjectCommandsEvent::InsertRefused {
                pane: self.setup.launch.pane,
                reason,
            });
            return;
        }
        let cursor = request.command.chars().count();
        self.levels
            .current_mut()
            .tell_fish(FishMessage::Edit(TypedText {
                text: request.command,
                cursor,
            }));
        self.note_change();
    }

    fn check_insert_allowed(
        &mut self,
        request: &InsertProjectCommand,
    ) -> Result<(), InsertRefusalReason> {
        if !has_no_control_characters(&request.command) {
            return Err(InsertRefusalReason::UnsafeCommand);
        }
        if !self.matches_expected_pane(request) {
            return Err(InsertRefusalReason::PaneChanged);
        }
        if !self.has_hidden_fish() || self.levels.current().fish.is_none() {
            return Err(InsertRefusalReason::NoEditableCommandLine);
        }
        if !self.is_ready_for_insertion() {
            return Err(InsertRefusalReason::PaneBusy);
        }
        let is_empty = self
            .levels
            .current_mut()
            .fish
            .as_mut()
            .is_some_and(|fish| fish.is_command_line_empty());
        if !is_empty {
            return Err(InsertRefusalReason::DraftPresent);
        }
        Ok(())
    }

    fn matches_expected_pane(&self, request: &InsertProjectCommand) -> bool {
        let level = self.levels.current();
        let is_first_local = !level.lies_above_another_shell()
            && !level.is_asked_through_the_terminal()
            && !level.has_become_plain;
        let same_shell = self.setup.shell.id == request.expected_shell;
        let same_folder = folders_match(&level.facts.folder, &request.expected_folder);
        is_first_local && same_shell && same_folder
    }

    fn is_ready_for_insertion(&self) -> bool {
        let level = self.levels.current();
        let has_no_pending = self.held_input.is_empty()
            && !self.expects_submission
            && self.view.waiting_submission.is_none()
            && !self.view.runs_when_drawn
            && level.completing.menu().is_none();
        has_no_pending && level.is_fish_showing_prompt()
    }

    pub(super) fn check_strict_first_command_at_start(&mut self) {
        if self.strict_first_command.is_none() || self.has_hidden_fish() {
            return;
        }
        self.cancel_strict_first_command(LaunchNotRunReason::ReadinessUncertain);
    }

    pub(super) fn run_strict_first_command(&mut self, ready_folder: &Path) {
        let Some(strict) = self.strict_first_command.take() else {
            return;
        };
        let level = self.levels.current();
        let is_ready_first_shell = level.identity.number == LevelNumber::FIRST
            && !level.is_asked_through_the_terminal()
            && !level.has_become_plain
            && level.fish.is_some()
            && has_no_control_characters(&strict.command);
        if !is_ready_first_shell {
            self.report_launch_not_run(LaunchNotRunReason::ReadinessUncertain);
            return;
        }
        if !folders_match(ready_folder, &strict.expected_folder) {
            self.report_launch_not_run(LaunchNotRunReason::WrongFolder);
            return;
        }
        let cursor = strict.command.chars().count();
        self.levels
            .current_mut()
            .tell_fish(FishMessage::Edit(TypedText {
                text: strict.command,
                cursor,
            }));
        self.view.runs_when_drawn = true;
    }

    pub(super) fn cancel_strict_first_command(&mut self, reason: LaunchNotRunReason) {
        if self.strict_first_command.take().is_some() {
            self.report_launch_not_run(reason);
        }
    }

    fn report_launch_not_run(&self, reason: LaunchNotRunReason) {
        self.send_project_command_event(ProjectCommandsEvent::LaunchNotRun {
            pane: self.setup.launch.pane,
            reason,
        });
    }

    fn send_project_command_event(&self, event: ProjectCommandsEvent) {
        (self.setup.links.send_event)(Event::ProjectCommands(event));
    }
}
