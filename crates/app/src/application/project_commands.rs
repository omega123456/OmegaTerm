use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::Context;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::notices::NoticeEvent;
use omegaterm_engine::contract::project_commands::{
    InsertProjectCommand, LaunchProjectCommand, ProjectCommand, ProjectCommandsEvent,
    ProjectCommandsQuery, ProjectCommandsRequest, ProjectCommandsRound, ProjectCommandsSnapshot,
};
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::shells::{PaneLaunch, ShellId};
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::project_commands::safety::folders_match;
use omegaterm_engine::workspace::split_tree::{Edge, Neighbour};
use omegaterm_engine::workspace::state::WorkspaceStep;
use omegaterm_engine::workspace::tabs::TabStart;

use super::changing::NO_ROOM_NOTE;
use super::open_list::OpenList;
use super::pane_state::PaneState;
use super::state::Application;

const MOST_RECENTS_PER_PROJECT: usize = 5;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecentProjectCommand {
    pub source_file: PathBuf,
    pub name: String,
}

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
    recents: HashMap<PathBuf, Vec<RecentProjectCommand>>,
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

    pub fn recents_for(&self, project_root: &Path) -> &[RecentProjectCommand] {
        self.recents.get(project_root).map_or(&[], Vec::as_slice)
    }

    fn record_recent(&mut self, project_root: PathBuf, recent: RecentProjectCommand) {
        let entries = self.recents.entry(project_root).or_default();
        entries.retain(|existing| existing != &recent);
        entries.insert(0, recent);
        entries.truncate(MOST_RECENTS_PER_PROJECT);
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

struct StartedProjectPane<'start> {
    launch: PaneLaunch,
    command: Option<String>,
    expected_folder: &'start Path,
}

struct ReadAnswer {
    round: ProjectCommandsRound,
    snapshot: Arc<ProjectCommandsSnapshot>,
}

impl Application {
    pub const fn project_commands(&self) -> &ProjectCommandsState {
        &self.project_commands
    }

    pub(crate) fn switch_project_commands(&mut self, cx: &mut Context<Self>) {
        if self.open_list == Some(OpenList::ProjectCommands) {
            self.close_list(cx);
            return;
        }
        let Some(pane) = self.workspace.focused_pane().map(|pane| pane.id) else {
            return;
        };
        let Some(state) = self.pane(pane) else {
            return;
        };
        let query = self.project_commands.start_round(RoundTarget {
            pane,
            shell: state.shell.clone(),
            folder: state.folder.clone(),
        });
        self.open_list = Some(OpenList::ProjectCommands);
        self.request(Request::ProjectCommands(ProjectCommandsRequest::Read(
            query,
        )));
        self.give_keyboard_back(cx);
        cx.notify();
    }

    pub(super) fn stop_project_commands(&mut self) {
        self.project_commands.clear_active();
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
        if let Some(active) = &mut self.project_commands.active {
            active.snapshot = Some(answer.snapshot);
        }
        cx.notify();
    }

    fn is_matching_project_commands_answer(
        &self,
        round: ProjectCommandsRound,
        snapshot: &ProjectCommandsSnapshot,
    ) -> bool {
        if self.open_list != Some(OpenList::ProjectCommands) {
            return false;
        }
        let Some(active) = self.project_commands.active() else {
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
        if self.open_list != Some(OpenList::ProjectCommands) {
            return;
        }
        let Some(active) = self.project_commands.active().cloned() else {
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
        let query = self.project_commands.start_round(RoundTarget {
            pane,
            shell: live.shell.clone(),
            folder: live.folder.clone(),
        });
        self.request(Request::ProjectCommands(ProjectCommandsRequest::Read(
            query,
        )));
        cx.notify();
    }

    pub fn insert_project_command(&mut self, command: &ProjectCommand, cx: &mut Context<Self>) {
        let Some(invocation) = command.insert_invocation.clone() else {
            return;
        };
        let Some(active) = self.project_commands.active().cloned() else {
            return;
        };
        self.remember_recent_command(&active, command);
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
        let Some(active) = self.project_commands.active().cloned() else {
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
        self.remember_recent_command(&active, wanted.command);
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

    fn remember_recent_command(
        &mut self,
        active: &ActiveProjectCommands,
        command: &ProjectCommand,
    ) {
        let project_root = active.snapshot.as_ref().map_or_else(
            || active.folder.clone(),
            |snapshot| snapshot.project_root.clone(),
        );
        self.project_commands.record_recent(
            project_root,
            RecentProjectCommand {
                source_file: command.source_file.clone(),
                name: command.name.clone(),
            },
        );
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
        self.workspace = launched.step.workspace;
        for pane in launched.step.panes_to_stop {
            self.panes.remove(&pane);
            self.receive_notice(NoticeEvent::Removed(pane), cx);
            self.request(Request::ClosePane(pane));
        }
        let mut remaining_command = Some(launched.command);
        for launch in launched.step.panes_to_start {
            self.start_project_command_pane(StartedProjectPane {
                launch,
                command: remaining_command.take(),
                expected_folder: launched.expected_folder,
            });
        }
        self.finish_workspace_step(cx);
    }

    fn start_project_command_pane(&mut self, started: StartedProjectPane<'_>) {
        let pane = started.launch.pane;
        let state = PaneState::starting(&started.launch, &self.home);
        self.panes.insert(pane, state);
        let Some(command) = started.command else {
            self.request(Request::OpenPane {
                launch: started.launch,
                size: PaneSize::default(),
            });
            return;
        };
        self.request(Request::ProjectCommands(ProjectCommandsRequest::OpenPane(
            LaunchProjectCommand {
                launch: started.launch,
                size: PaneSize::default(),
                command,
                expected_folder: started.expected_folder.to_path_buf(),
            },
        )));
    }
}
