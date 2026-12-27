use gpui::Context;
use omegaterm_engine::contract::identifiers::PaneId;

use super::events::ApplicationEvent;
use super::pane_state::PaneState;
use super::state::Application;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OpenList {
    Notices,
    Layouts,
    Snapshots,
    Agents,
    ProjectCommands,
}

impl Application {
    pub const fn open_list(&self) -> Option<OpenList> {
        self.open_list
    }

    pub fn switch_list(&mut self, wanted: OpenList, cx: &mut Context<Self>) {
        if wanted == OpenList::ProjectCommands {
            self.switch_project_commands(cx);
            return;
        }
        if self.open_list == Some(OpenList::ProjectCommands) {
            self.stop_project_commands();
        }
        if self.open_list == Some(wanted) {
            self.close_list(cx);
            return;
        }
        self.open_list = Some(wanted);
        self.give_keyboard_back(cx);
        cx.notify();
    }

    pub(crate) fn switch_agent_overview(&mut self, cx: &mut Context<Self>) {
        self.switch_list(OpenList::Agents, cx);
    }

    pub(crate) fn open_overview_pane(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        let is_list_open = self.open_list == Some(OpenList::Agents);
        let is_agent_pane = self.workspace.pane(pane).is_some()
            && self.pane(pane).is_some_and(PaneState::has_agent);
        let is_wanted = is_list_open && is_agent_pane;
        if !is_wanted {
            return;
        }
        self.close_list(cx);
        self.focus_pane(pane, cx);
    }

    pub fn close_list(&mut self, cx: &mut Context<Self>) {
        if self.open_list == Some(OpenList::Notices) {
            self.tell_that_agents_still_wait(cx);
        }
        if self.open_list == Some(OpenList::ProjectCommands) {
            self.stop_project_commands();
        }
        self.open_list = None;
        self.give_keyboard_back(cx);
        cx.notify();
    }

    pub(super) fn give_keyboard_back(&self, cx: &mut Context<Self>) {
        let Some(list) = self.open_list else {
            self.give_keyboard_to_pane(cx);
            return;
        };
        cx.emit(ApplicationEvent::KeyboardWantedInList(list));
    }
}
