use gpui::{Pixels, Point};
use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::identifiers::{GroupId, PaneId, TabId};
use omegaterm_engine::contract::notices::NoticeEvent;
use omegaterm_engine::contract::remembered_state::SettingsPage;

use crate::window::update_stage::UpdateRequest;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum RenamedItem {
    Tab(TabId),
    Group(GroupId),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PaneCommand {
    Copy,
    Paste,
    Find,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WantedPaneCommand {
    pub pane: PaneId,
    pub command: PaneCommand,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MenuKind {
    NewTab,
    Tab(TabId),
    Group(GroupId),
    Pane(PaneId),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WantedMenu {
    pub kind: MenuKind,
    pub position: Point<Pixels>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReceivedPaneEvent {
    pub pane: PaneId,
    pub event: PaneEvent,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ApplicationEvent {
    MenuWanted(WantedMenu),
    PaneChanged(ReceivedPaneEvent),
    PaneCommandWanted(WantedPaneCommand),
    KeyboardWantedInPane,
    RenamingWanted(RenamedItem),
    QuestionAsked,
    QuestionAnswered,
    SettingsWanted(Option<SettingsPage>),
    NotificationListWanted,
    NextWaitingWanted,
    NotificationsAccepted,
    UpdateWanted(UpdateRequest),
    RestartAgreed,
    NoticeReceived(NoticeEvent),
    AppearanceChanged,
    ReadyToQuit,
}
