use gpui::Context;
use omegaterm_engine::contract::identifiers::{PaneId, TabId};
use omegaterm_engine::contract::input::{Paste, PasteStyle};
use omegaterm_engine::contract::layout::{TabBarMode, WindowPlacement};
use omegaterm_engine::contract::notices::NoticeEvent;
use omegaterm_engine::contract::remote::RepeatableLogin;
use omegaterm_engine::contract::requests::{PaneRequest, Request, ServerPaneLaunch, VisiblePanes};
use omegaterm_engine::contract::settings::{NumberLimits, SettingChange, SettingsRequest};
use omegaterm_engine::contract::shells::{PaneLaunch, ShellId};
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::workspace::panes::PanePlacement;
use omegaterm_engine::workspace::split_tree::{Edge, Neighbour};
use omegaterm_engine::workspace::state::{Workspace, WorkspaceStep};
use omegaterm_engine::workspace::tab_room::TabRoom;

use super::events::{ApplicationEvent, PaneCommand, WantedPaneCommand};
use super::feedback::Feedback;
use super::pane_state::PaneState;
use super::questions::{ClosingTarget, PastedLines};
use super::server_splits::NOT_REPEATABLE_NOTE;
use super::state::Application;

pub(crate) const NO_ROOM_NOTE: &str = "There is no room for another pane";
pub(crate) const NOBODY_WAITS_NOTE: &str = "No agent is waiting for you";
const TEXT_SIZE_STEP: f64 = 1.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TextSizeChange {
    Bigger,
    Smaller,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PaneMove {
    pub moved: PaneId,
    pub target: Neighbour,
}

pub(super) struct OpeningStep<RequestToOpen> {
    pub step: WorkspaceStep,
    pub request_to_open: RequestToOpen,
}

pub(super) fn usual_request_to_open(launch: PaneLaunch) -> Request {
    Request::OpenPane {
        launch,
        size: PaneSize::default(),
    }
}

fn request_to_open_on_server(launch: PaneLaunch, login: RepeatableLogin) -> Request {
    Request::OpenPaneOnServer(ServerPaneLaunch {
        launch,
        size: PaneSize::default(),
        login,
    })
}

impl Application {
    pub fn change_workspace(&mut self, next: Workspace, cx: &mut Context<Self>) {
        self.take_step(next.into(), cx);
    }

    pub fn change_with(
        &mut self,
        change: impl FnOnce(&Workspace) -> Workspace,
        cx: &mut Context<Self>,
    ) {
        self.change_workspace(change(&self.workspace), cx);
    }

    pub fn change_workspace_and_type(&mut self, next: Workspace, cx: &mut Context<Self>) {
        self.take_step_and_type(next.into(), cx);
    }

    pub fn take_step_and_type(&mut self, step: WorkspaceStep, cx: &mut Context<Self>) {
        self.take_step(step, cx);
        self.give_keyboard_to_pane(cx);
    }

    pub fn take_step(&mut self, step: WorkspaceStep, cx: &mut Context<Self>) {
        let opening = OpeningStep {
            step,
            request_to_open: usual_request_to_open,
        };
        self.take_opening_step(opening, cx);
    }

    pub(super) fn take_opening_step(
        &mut self,
        opening: OpeningStep<impl FnMut(PaneLaunch) -> Request>,
        cx: &mut Context<Self>,
    ) {
        let OpeningStep {
            step,
            mut request_to_open,
        } = opening;
        self.workspace = step.workspace;
        for pane in step.panes_to_stop {
            self.panes.remove(&pane);
            self.receive_notice(NoticeEvent::Removed(pane), cx);
            self.request(Request::ClosePane(pane));
        }
        for launch in step.panes_to_start {
            let state = PaneState::starting(&launch, &self.home);
            self.panes.insert(launch.pane, state);
            self.request(request_to_open(launch));
        }
        self.note_visited_pane();
        self.name_tabs_after_projects();
        self.follow_open_agents(cx);
        self.request(Request::SaveLayout(self.workspace.layout().clone()));
        cx.notify();
    }

    fn name_tabs_after_projects(&mut self) {
        let name_of = |pane: PaneId| self.panes.get(&pane).map(PaneState::name_for_a_tab);
        self.workspace = self.workspace.with_automatic_names(name_of);
    }

    pub fn request_from_pane(&self, pane: PaneId, request: PaneRequest) {
        self.request(Request::Pane { pane, request });
    }

    pub fn report_visible_panes(&mut self, visible: VisiblePanes) {
        self.visible.clone_from(&visible);
        self.request(Request::ReportVisiblePanes(visible));
    }

    pub fn give_keyboard_to_pane(&self, cx: &mut Context<Self>) {
        cx.emit(ApplicationEvent::KeyboardWantedInPane);
    }

    pub fn open_tab(&mut self, shell: &ShellId, cx: &mut Context<Self>) {
        let group = self.workspace.active_group();
        self.take_step_and_type(self.workspace.open_tab(shell, group), cx);
    }

    pub fn open_default_tab(&mut self, cx: &mut Context<Self>) {
        self.open_tab(&self.workspace.default_shell().clone(), cx);
    }

    pub fn add_group(&mut self, cx: &mut Context<Self>) {
        self.change_workspace(self.workspace.with_new_group(), cx);
    }

    pub fn show_tab(&mut self, tab: TabId, cx: &mut Context<Self>) {
        self.change_workspace_and_type(self.workspace.with_shown_tab(tab), cx);
    }

    pub fn focus_pane(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        self.change_workspace_and_type(self.workspace.with_focused_pane(pane), cx);
    }

    pub fn note_focused_pane(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        let is_known = self.workspace.focused_pane().map(|focused| focused.id) == Some(pane);
        if !is_known {
            self.change_workspace(self.workspace.with_focused_pane(pane), cx);
        }
    }

    pub fn split_pane(&mut self, neighbour: Neighbour, cx: &mut Context<Self>) {
        let Some(step) = self.step_that_splits(neighbour) else {
            self.show_note(NO_ROOM_NOTE, cx);
            return;
        };
        if self.has_login_that_can_not_be_repeated(neighbour.pane) {
            self.show_note(NOT_REPEATABLE_NOTE, cx);
        }
        let mut login = self.repeatable_login(Some(neighbour.pane)).cloned();
        let request_to_open = |launch| match login.take() {
            Some(login) => request_to_open_on_server(launch, login),
            None => usual_request_to_open(launch),
        };
        let opening = OpeningStep {
            step,
            request_to_open,
        };
        self.take_opening_step(opening, cx);
        self.give_keyboard_to_pane(cx);
    }

    pub fn split_pane_on_this_computer(&mut self, neighbour: Neighbour, cx: &mut Context<Self>) {
        self.take_step_if_allowed(self.step_that_splits(neighbour), cx);
    }

    fn step_that_splits(&self, neighbour: Neighbour) -> Option<WorkspaceStep> {
        self.placement_beside(neighbour)
            .and_then(|placement| self.workspace.split_pane(placement))
    }

    pub fn move_pane(&mut self, wanted: PaneMove, cx: &mut Context<Self>) {
        let PaneMove { moved, target } = wanted;
        if moved == target.pane {
            return;
        }
        let step = self
            .placement_beside(target)
            .and_then(|placement| self.workspace.with_pane_moved(moved, placement))
            .map(WorkspaceStep::from);
        self.take_step_if_allowed(step, cx);
    }

    pub fn has_room_beside(&self, neighbour: Neighbour) -> bool {
        self.step_that_splits(neighbour).is_some()
    }

    pub(super) fn placement_beside(&self, neighbour: Neighbour) -> Option<PanePlacement> {
        self.room.map(|room| PanePlacement { neighbour, room })
    }

    fn take_step_if_allowed(&mut self, step: Option<WorkspaceStep>, cx: &mut Context<Self>) {
        let Some(step) = step else {
            self.show_note(NO_ROOM_NOTE, cx);
            return;
        };
        self.take_step_and_type(step, cx);
    }

    pub fn move_pane_to_own_tab(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        self.change_workspace_and_type(self.workspace.with_pane_in_own_tab(pane), cx);
    }

    pub fn move_divider(&mut self, towards: Edge, cx: &mut Context<Self>) {
        let Some(pane) = self.workspace.focused_pane().map(|pane| pane.id) else {
            return;
        };
        self.change_workspace_and_type(self.workspace.with_divider_moved(pane, towards), cx);
    }

    pub(super) fn close_now(&mut self, target: ClosingTarget, cx: &mut Context<Self>) {
        let step = match target {
            ClosingTarget::Pane(pane) => self.workspace.close_pane(pane),
            ClosingTarget::Tab(tab) => self.workspace.close_tab(tab),
        };
        self.take_step(step, cx);
        self.give_keyboard_back(cx);
        if let Some(closed) = self.workspace.just_closed() {
            self.show_feedback(Feedback::Reopen(closed), cx);
        }
    }

    pub fn reopen_closed(&mut self, cx: &mut Context<Self>) {
        self.hide_feedback(cx);
        let missing_folders = self.workspace.missing_folders_of_closed();
        self.take_step_and_type(self.workspace.reopen_closed(), cx);
        self.note_missing_folders(missing_folders, cx);
    }

    pub fn switch_tab_bar(&mut self, cx: &mut Context<Self>) {
        let next_mode = self.other_tab_bar_mode();
        self.change_workspace(self.workspace.with_tab_bar_mode(next_mode), cx);
    }

    fn other_tab_bar_mode(&self) -> TabBarMode {
        if self.has_icon_only_tab_bar() {
            return TabBarMode::Open;
        }
        TabBarMode::Icons
    }

    pub fn note_window_placement(&mut self, placement: WindowPlacement, cx: &mut Context<Self>) {
        self.change_workspace(self.workspace.with_window(placement), cx);
    }

    pub fn note_window_width(&mut self, is_narrow: bool, cx: &mut Context<Self>) {
        if self.is_window_narrow != is_narrow {
            self.is_window_narrow = is_narrow;
            cx.notify();
        }
    }

    pub fn note_room(&mut self, room: TabRoom) {
        self.room = Some(room);
    }

    pub fn change_text_size(&self, change: TextSizeChange) {
        let step = match change {
            TextSizeChange::Bigger => TEXT_SIZE_STEP,
            TextSizeChange::Smaller => -TEXT_SIZE_STEP,
        };
        let limits = NumberLimits::FONT_SIZE;
        let size = (self.settings.look.font_size + step).clamp(limits.minimum, limits.maximum);
        self.change_settings(SettingsRequest::Change(SettingChange::FontSize(size)));
    }

    pub fn send_pane_command(&self, command: PaneCommand, cx: &mut Context<Self>) {
        if let Some(pane) = self.workspace.focused_pane() {
            let wanted = WantedPaneCommand {
                pane: pane.id,
                command,
            };
            cx.emit(ApplicationEvent::PaneCommandWanted(wanted));
        }
    }

    pub(super) fn paste(&self, pasted: PastedLines, style: PasteStyle) {
        let paste = Paste {
            text: pasted.text,
            style,
        };
        self.request_from_pane(pasted.pane, PaneRequest::Paste(paste));
    }
}
