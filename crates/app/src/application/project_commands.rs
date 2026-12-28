use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::Context;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::project_commands::{
    InsertProjectCommand, LaunchProjectCommand, ProjectCommand, ProjectCommandsEvent,
    ProjectCommandsQuery, ProjectCommandsRequest, ProjectCommandsRound, ProjectCommandsSnapshot,
};
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::project_commands::safety::folders_match;
use omegaterm_engine::workspace::split_tree::{Edge, Neighbour};
use omegaterm_engine::workspace::state::WorkspaceStep;
use omegaterm_engine::workspace::tabs::TabStart;

use super::changing::{NO_ROOM_NOTE, OpeningStep, usual_request_to_open};
use super::command_palette::{ChosenProjectCommand, RecentChoice};
use super::open_list::OpenList;
use super::state::Application;

#[derive(Clone, Debug)]
pub struct ActiveProjectCommands {
    pub round: ProjectCommandsRound,
    pub pane: PaneId,
    pub shell: ShellId,
    pub folder: PathBuf,
    pub snapshot: Option<Arc<ProjectCommandsSnapshot>>,
}

#[derive(Default)]
pub struct ProjectCommandsState {
    next_round: u64,
    active: Option<ActiveProjectCommands>,
}

struct RoundTarget {
    pane: PaneId,
    shell: ShellId,
    folder: PathBuf,
}

impl ProjectCommandsState {
    pub const fn active(&self) -> Option<&ActiveProjectCommands> {
        self.active.as_ref()
    }

    fn start_round(&mut self, target: RoundTarget) -> ProjectCommandsQuery {
        self.next_round += 1;
        let round = ProjectCommandsRound(self.next_round);
        self.active = Some(ActiveProjectCommands {
            round,
            pane: target.pane,
            shell: target.shell.clone(),
            folder: target.folder.clone(),
            snapshot: None,
        });
        ProjectCommandsQuery {
            round,
            pane: target.pane,
            shell: target.shell,
            folder: target.folder,
        }
    }

    fn clear_active(&mut self) {
        self.active = None;
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectCommandSpot {
    NewTab,
    Split(Edge),
}

pub struct WantedProjectLaunch<'launch> {
    pub command: &'launch ProjectCommand,
    pub spot: ProjectCommandSpot,
}

struct LaunchPlace<'place> {
    source_pane: PaneId,
    folder: &'place Path,
    spot: ProjectCommandSpot,
}

struct LaunchStep<'step> {
    step: WorkspaceStep,
    command: String,
    expected_folder: &'step Path,
}

struct ReadAnswer {
    round: ProjectCommandsRound,
    snapshot: Arc<ProjectCommandsSnapshot>,
}

impl Application {
    pub const fn project_commands(&self) -> &ProjectCommandsState {
        &self.command_palette.project_commands
    }

    pub(super) fn read_project_commands(&mut self, pane: PaneId) {
        let Some(state) = self.pane(pane) else {
            return;
        };
        let query = self
            .command_palette
            .project_commands
            .start_round(RoundTarget {
                pane,
                shell: state.shell.clone(),
                folder: state.folder.clone(),
            });
        self.request(Request::ProjectCommands(ProjectCommandsRequest::Read(
            query,
        )));
    }

    pub(super) fn stop_project_commands(&mut self) {
        self.command_palette.project_commands.clear_active();
        self.request(Request::ProjectCommands(
            ProjectCommandsRequest::StopReading,
        ));
    }

    pub(super) fn receive_project_commands(
        &mut self,
        event: ProjectCommandsEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            ProjectCommandsEvent::Read { round, snapshot } => {
                self.accept_project_commands(ReadAnswer { round, snapshot }, cx);
            }
            ProjectCommandsEvent::InsertRefused { reason, .. } => {
                self.show_note(reason.message(), cx);
            }
            ProjectCommandsEvent::LaunchNotRun { reason, .. } => {
                self.show_note(reason.message(), cx);
            }
        }
    }

    fn accept_project_commands(&mut self, answer: ReadAnswer, cx: &mut Context<Self>) {
        if !self.is_matching_project_commands_answer(answer.round, &answer.snapshot) {
            return;
        }
        if let Some(active) = &mut self.command_palette.project_commands.active {
            active.snapshot = Some(answer.snapshot);
        }
        cx.notify();
    }

    fn is_matching_project_commands_answer(
        &self,
        round: ProjectCommandsRound,
        snapshot: &ProjectCommandsSnapshot,
    ) -> bool {
        if self.open_list != Some(OpenList::CommandPalette) {
            return false;
        }
        let Some(active) = self.project_commands().active() else {
            return false;
        };
        if active.round != round || active.pane != snapshot.pane {
            return false;
        }
        let Some(live) = self.pane(active.pane) else {
            return false;
        };
        let same_shell = live.shell == active.shell && snapshot.shell == active.shell;
        let same_folder = folders_match(&live.folder, &active.folder)
            && folders_match(&snapshot.folder, &active.folder);
        same_shell && same_folder
    }

    pub(super) fn follow_pane_change_for_project_commands(
        &mut self,
        pane: PaneId,
        cx: &mut Context<Self>,
    ) {
        if self.open_list != Some(OpenList::CommandPalette) {
            return;
        }
        let Some(active) = self.project_commands().active().cloned() else {
            return;
        };
        if active.pane != pane {
            return;
        }
        let Some(live) = self.pane(pane) else {
            self.close_list(cx);
            return;
        };
        let has_changed =
            live.shell != active.shell || !folders_match(&live.folder, &active.folder);
        if !has_changed {
            return;
        }
        self.read_project_commands(pane);
        cx.notify();
    }

    pub fn insert_project_command(&mut self, command: &ProjectCommand, cx: &mut Context<Self>) {
        let Some(invocation) = command.insert_invocation.clone() else {
            return;
        };
        let Some(active) = self.project_commands().active().cloned() else {
            return;
        };
        self.remember_project_command(command);
        self.close_list(cx);
        self.request(Request::ProjectCommands(ProjectCommandsRequest::Insert(
            InsertProjectCommand {
                pane: active.pane,
                expected_shell: active.shell,
                expected_folder: active.folder,
                command: invocation,
            },
        )));
    }

    pub fn launch_project_command(
        &mut self,
        wanted: WantedProjectLaunch<'_>,
        cx: &mut Context<Self>,
    ) {
        let Some(invocation) = wanted.command.launch_invocation.clone() else {
            return;
        };
        let Some(active) = self.project_commands().active().cloned() else {
            return;
        };
        let step = self.step_for_project_command(&LaunchPlace {
            source_pane: active.pane,
            folder: &wanted.command.working_folder,
            spot: wanted.spot,
        });
        let Some(step) = step else {
            self.show_note(NO_ROOM_NOTE, cx);
            return;
        };
        self.remember_project_command(wanted.command);
        self.close_list(cx);
        self.take_project_command_step(
            LaunchStep {
                step,
                command: invocation,
                expected_folder: &wanted.command.working_folder,
            },
            cx,
        );
    }

    fn remember_project_command(&mut self, command: &ProjectCommand) {
        let chosen = ChosenProjectCommand::of(command);
        self.remember_choice(RecentChoice::ProjectCommand(chosen));
    }

    fn step_for_project_command(&self, place: &LaunchPlace<'_>) -> Option<WorkspaceStep> {
        match place.spot {
            ProjectCommandSpot::NewTab => {
                Some(self.project_command_tab_in(place.source_pane, place.folder))
            }
            ProjectCommandSpot::Split(edge) => {
                let neighbour = Neighbour {
                    pane: place.source_pane,
                    edge,
                };
                self.placement_beside(neighbour)
                    .and_then(|placement| self.workspace.split_pane_in(placement, place.folder))
            }
        }
    }

    fn project_command_tab_in(&self, source_pane: PaneId, folder: &Path) -> WorkspaceStep {
        let group = match self.workspace.tab_holding(source_pane) {
            Some(tab) => tab.group,
            None => self.workspace.active_group(),
        };
        self.workspace.open_tab_in(&TabStart {
            shell: &self.shell_for_project_command_tab(source_pane),
            folder,
            group,
        })
    }

    fn shell_for_project_command_tab(&self, source_pane: PaneId) -> ShellId {
        let default = self.workspace.default_shell();
        let shell_of_pane = self.pane(source_pane).map(|pane| &pane.shell);
        shell_of_pane
            .filter(|shell| !matches!(shell, ShellId::Wsl(_)))
            .unwrap_or(default)
            .clone()
    }

    fn take_project_command_step(&mut self, launched: LaunchStep<'_>, cx: &mut Context<Self>) {
        let LaunchStep {
            step,
            command,
            expected_folder,
        } = launched;
        let mut remaining_command = Some(command);
        let request_to_open = |launch| match remaining_command.take() {
            Some(command) => request_to_launch(LaunchProjectCommand {
                launch,
                size: PaneSize::default(),
                command,
                expected_folder: expected_folder.to_path_buf(),
            }),
            None => usual_request_to_open(launch),
        };
        let opening = OpeningStep {
            step,
            request_to_open,
        };
        self.take_opening_step(opening, cx);
        self.give_keyboard_to_pane(cx);
    }
}

const fn request_to_launch(launched: LaunchProjectCommand) -> Request {
    Request::ProjectCommands(ProjectCommandsRequest::OpenPane(launched))
}
