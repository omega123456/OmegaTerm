use gpui::Context;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::workspace::split_tree::{Edge, Neighbour};
use omegaterm_engine::workspace::tabs::Step;

use crate::application::changing::TextSizeChange;
use crate::application::events::{ApplicationEvent, PaneCommand, RenamedItem};
use crate::application::naming_layouts::LayoutSource;
use crate::application::open_list::OpenList;
use crate::application::questions::ClosingTarget;
use crate::application::state::Application;
use crate::application::worktrees::making::{WorktreeSource, WorktreeSpot};

use super::availability::explains_a_refused_shortcut;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PaneShortcut {
    pub pane: PaneId,
    pub action: ShortcutAction,
}

pub fn run_in_pane(
    application: &mut Application,
    wanted: PaneShortcut,
    cx: &mut Context<Application>,
) {
    if wanted.action.is_retired() {
        return;
    }
    application.focus_pane(wanted.pane, cx);
    run_shortcut(application, wanted.action, cx);
}

pub fn run_shortcut(
    application: &mut Application,
    action: ShortcutAction,
    cx: &mut Context<Application>,
) {
    let pane = application.workspace().focused_pane().map(|pane| pane.id);
    let reason = application.availability_of(action, pane).reason();
    let refusal = reason.filter(|_| explains_a_refused_shortcut(action));
    if let Some(reason) = refusal {
        application.show_note(reason, cx);
        return;
    }
    run_available_action(application, action, cx);
}

fn run_available_action(
    application: &mut Application,
    action: ShortcutAction,
    cx: &mut Context<Application>,
) {
    match action {
        ShortcutAction::SplitRight => application.split_focused_pane(Edge::Right, cx),
        ShortcutAction::SplitDown => application.split_focused_pane(Edge::Bottom, cx),
        ShortcutAction::DuplicatePane | ShortcutAction::NewAgent => {}
        ShortcutAction::ClosePane => application.close_focused_pane(cx),
        ShortcutAction::Zoom => application.zoom_focused_pane(cx),
        ShortcutAction::EqualPanes => application.make_panes_equal(cx),
        ShortcutAction::FocusLeft => application.move_focus(Edge::Left, cx),
        ShortcutAction::FocusRight => application.move_focus(Edge::Right, cx),
        ShortcutAction::FocusUp => application.move_focus(Edge::Top, cx),
        ShortcutAction::FocusDown => application.move_focus(Edge::Bottom, cx),
        ShortcutAction::ResizeLeft => application.move_divider(Edge::Left, cx),
        ShortcutAction::ResizeRight => application.move_divider(Edge::Right, cx),
        ShortcutAction::ResizeUp => application.move_divider(Edge::Top, cx),
        ShortcutAction::ResizeDown => application.move_divider(Edge::Bottom, cx),
        ShortcutAction::NewTerminal => application.open_default_tab(cx),
        ShortcutAction::DuplicateTab => application.duplicate_shown_tab(cx),
        ShortcutAction::CloseTab => application.close_shown_tab(cx),
        ShortcutAction::ReopenClosed => application.reopen_closed(cx),
        ShortcutAction::NextTab => application.show_neighbour_tab(Step::Forward, cx),
        ShortcutAction::PreviousTab => application.show_neighbour_tab(Step::Back, cx),
        ShortcutAction::RenameTab => application.rename_shown_tab(cx),
        ShortcutAction::Sidebar => application.switch_tab_bar(cx),
        ShortcutAction::NextWaiting => application.go_to_next_waiting(cx),
        ShortcutAction::Notifications => application.go_to_notifications(cx),
        ShortcutAction::AgentOverview => application.switch_agent_overview(cx),
        ShortcutAction::ProjectCommands => application.switch_project_commands(cx),
        ShortcutAction::CommandPalette => application.switch_command_palette(cx),
        ShortcutAction::Copy => application.send_pane_command(PaneCommand::Copy, cx),
        ShortcutAction::Paste => application.send_pane_command(PaneCommand::Paste, cx),
        ShortcutAction::Find => application.send_pane_command(PaneCommand::Find, cx),
        ShortcutAction::FindNext => application.send_pane_command(PaneCommand::FindNext, cx),
        ShortcutAction::FindPrevious => {
            application.send_pane_command(PaneCommand::FindPrevious, cx);
        }
        ShortcutAction::ScrollToBottom => {
            application.send_pane_command(PaneCommand::ScrollToBottom, cx);
        }
        ShortcutAction::BiggerText => application.change_text_size(TextSizeChange::Bigger),
        ShortcutAction::SmallerText => application.change_text_size(TextSizeChange::Smaller),
        ShortcutAction::Settings => application.switch_settings(cx),
        ShortcutAction::ShowLayouts => application.switch_list(OpenList::Layouts, cx),
        ShortcutAction::SaveLayout => application.ask_for_layout_name(LayoutSource::OpenTabs, cx),
        ShortcutAction::ShowSnapshots => application.switch_list(OpenList::Snapshots, cx),
        ShortcutAction::TakeSnapshot => application.take_snapshot(cx),
        ShortcutAction::NewWorktree => application.want_worktree_at(WorktreeSpot::Tab, cx),
        ShortcutAction::SplitRightInWorktree => {
            application.want_worktree_at(WorktreeSpot::Beside(Edge::Right), cx);
        }
        ShortcutAction::SplitDownInWorktree => {
            application.want_worktree_at(WorktreeSpot::Beside(Edge::Bottom), cx);
        }
        ShortcutAction::SplitRightHere => application.split_focused_pane_here(Edge::Right, cx),
        ShortcutAction::SplitDownHere => application.split_focused_pane_here(Edge::Bottom, cx),
        ShortcutAction::CleanUpWorktrees => application.want_worktree_list(cx),
        ShortcutAction::ClosePaneAndRemoveWorktree => application.want_focused_worktree_removed(),
        ShortcutAction::MovePaneToOwnTab => application.move_focused_pane_to_own_tab(cx),
        ShortcutAction::NewGroup => application.add_group(cx),
        ShortcutAction::MoveTabToNewGroup => application.move_shown_tab_to_new_group(cx),
    }
}

impl Application {
    fn split_focused_pane(&mut self, edge: Edge, cx: &mut Context<Self>) {
        if let Some(pane) = self.workspace().focused_pane().map(|pane| pane.id) {
            self.split_pane(Neighbour { pane, edge }, cx);
        }
    }

    fn split_focused_pane_here(&mut self, edge: Edge, cx: &mut Context<Self>) {
        if let Some(pane) = self.workspace().focused_pane().map(|pane| pane.id) {
            self.split_pane_on_this_computer(Neighbour { pane, edge }, cx);
        }
    }

    fn close_focused_pane(&mut self, cx: &mut Context<Self>) {
        if let Some(pane) = self.workspace().focused_pane().map(|pane| pane.id) {
            self.close_when_agreed(ClosingTarget::Pane(pane), cx);
        }
    }

    fn want_worktree_at(&mut self, spot: WorktreeSpot, cx: &mut Context<Self>) {
        if let Some(pane) = self.workspace().focused_pane().map(|pane| pane.id) {
            self.want_worktree(WorktreeSource { pane, spot }, cx);
        }
    }

    fn want_focused_worktree_removed(&mut self) {
        if let Some(pane) = self.workspace().focused_pane().map(|pane| pane.id) {
            self.want_worktree_removed(pane);
        }
    }

    fn move_focused_pane_to_own_tab(&mut self, cx: &mut Context<Self>) {
        if let Some(pane) = self.workspace().focused_pane().map(|pane| pane.id) {
            self.move_pane_to_own_tab(pane, cx);
        }
    }

    fn zoom_focused_pane(&mut self, cx: &mut Context<Self>) {
        if let Some(pane) = self.workspace().focused_pane().map(|pane| pane.id) {
            self.change_workspace_and_type(self.workspace().with_zoom_switched(pane), cx);
        }
    }

    fn make_panes_equal(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.workspace().active_tab().map(|tab| tab.id) {
            self.change_workspace_and_type(self.workspace().with_equal_panes(tab), cx);
        }
    }

    fn move_focus(&mut self, towards: Edge, cx: &mut Context<Self>) {
        self.change_workspace_and_type(self.workspace().with_focus_moved(towards), cx);
    }

    fn duplicate_shown_tab(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.workspace().active_tab().map(|tab| tab.id) {
            self.take_step_and_type(self.workspace().duplicate_tab(tab), cx);
        }
    }

    fn close_shown_tab(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.workspace().active_tab().map(|tab| tab.id) {
            self.close_when_agreed(ClosingTarget::Tab(tab), cx);
        }
    }

    fn move_shown_tab_to_new_group(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.workspace().active_tab().map(|tab| tab.id) {
            self.change_workspace(self.workspace().with_tab_in_new_group(tab), cx);
        }
    }

    fn show_neighbour_tab(&mut self, step: Step, cx: &mut Context<Self>) {
        self.change_workspace_and_type(self.workspace().with_neighbour_tab_shown(step), cx);
    }

    fn rename_shown_tab(&self, cx: &mut Context<Self>) {
        if let Some(tab) = self.workspace().active_tab() {
            cx.emit(ApplicationEvent::RenamingWanted(RenamedItem::Tab(tab.id)));
        }
    }
}
