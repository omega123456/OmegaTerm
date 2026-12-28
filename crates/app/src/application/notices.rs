use gpui::Context;
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::notices::{NoticeEvent, NoticeRequest};
use omegaterm_engine::contract::requests::Request;

use crate::alerts::notice_list::NoticeList;
use crate::alerts::permission::NotificationPermission;

use super::changing::NOBODY_WAITS_NOTE;
use super::events::ApplicationEvent;
use super::open_list::OpenList;
use super::pane_state::PaneState;
use super::state::Application;

impl Application {
    pub const fn notices(&self) -> &NoticeList {
        &self.notices
    }

    pub const fn notification_permission(&self) -> NotificationPermission {
        self.permission
    }

    pub const fn is_in_front(&self) -> bool {
        self.visible.is_app_in_front
    }

    pub(super) fn can_be_seen(&self, pane: PaneId) -> bool {
        self.visible.is_app_in_front && self.visible.panes.contains(&pane)
    }

    pub(super) fn has_agent(&self, pane: PaneId) -> bool {
        self.pane(pane).is_some_and(|state| state.agent.is_some())
    }

    pub(super) fn receive_notice(&mut self, event: NoticeEvent, cx: &mut Context<Self>) {
        self.notices = self.notices.after(&event);
        self.offer_notifications_when_useful(cx);
        cx.emit(ApplicationEvent::NoticeReceived(event));
        cx.notify();
    }

    pub fn switch_notice_list(&mut self, cx: &mut Context<Self>) {
        let is_opening = self.open_list != Some(OpenList::Notices);
        if is_opening {
            self.move_agents_under_the_bell(cx);
        }
        self.switch_list(OpenList::Notices, cx);
    }

    pub fn go_to_notifications(&mut self, cx: &mut Context<Self>) {
        if self.can_go_to_agent_card() {
            cx.emit(ApplicationEvent::KeyboardWantedInAgentCard);
            return;
        }
        self.switch_notice_list(cx);
    }

    pub fn mark_all_notices_read(&self) {
        self.request(Request::Notices(NoticeRequest::MarkAllRead));
    }

    pub fn open_notice(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        self.open_list = None;
        self.request(Request::Notices(NoticeRequest::MarkRead(pane)));
        self.focus_pane(pane, cx);
    }

    pub fn go_to_next_waiting(&mut self, cx: &mut Context<Self>) {
        let Some(pane) = self.next_waiting_pane() else {
            self.show_note(NOBODY_WAITS_NOTE, cx);
            return;
        };
        self.focus_pane(pane, cx);
    }

    pub(crate) fn has_next_waiting(&self) -> bool {
        self.next_waiting_pane().is_some()
    }

    fn next_waiting_pane(&self) -> Option<PaneId> {
        self.next_pane_that_needs_the_person()
            .or_else(|| self.notices.first_unread_pane())
    }

    fn next_pane_that_needs_the_person(&self) -> Option<PaneId> {
        let panes = self.workspace.all_panes();
        let focused = self.workspace.focused_pane().map(|pane| pane.id);
        let first_after_focused = panes
            .iter()
            .position(|pane| Some(*pane) == focused)
            .map_or(0, |position| position + 1);
        let (earlier, later) = panes.split_at(first_after_focused);
        later
            .iter()
            .chain(earlier)
            .copied()
            .find(|pane| self.status_of(*pane) == Some(AgentStatus::NeedsYou))
    }

    pub fn use_notification_permission(
        &mut self,
        permission: NotificationPermission,
        cx: &mut Context<Self>,
    ) {
        if self.permission != permission {
            log::info!("system notifications: {permission:?}");
        }
        self.permission = permission;
        self.offer_notifications_when_useful(cx);
        cx.notify();
    }

    pub(super) fn offer_notifications_when_useful(&mut self, cx: &mut Context<Self>) {
        let has_agent = self.panes.values().any(PaneState::has_agent);
        let has_something_to_tell = has_agent || self.notices.has_command();
        let can_ask = self.permission == NotificationPermission::NotAsked;
        if has_something_to_tell && can_ask && !self.strip.asks_about_notifications {
            self.ask_about_notifications(true, cx);
        }
    }

    pub fn accept_notifications(&mut self, cx: &mut Context<Self>) {
        self.ask_about_notifications(false, cx);
        cx.emit(ApplicationEvent::NotificationsAccepted);
    }

    pub fn open_notification_settings(&self, cx: &gpui::App) {
        self.system.open_notification_settings(cx);
    }
}
