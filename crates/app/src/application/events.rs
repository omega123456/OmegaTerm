use gpui::{Pixels, Point};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::identifiers::{GroupId, PaneId, TabId};
use omegaterm_engine::contract::notices::NoticeEvent;

use crate::window::update_stage::UpdateRequest;

use super::agent_offers::AgentAnnouncement;
use super::open_list::OpenList;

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
    FindNext,
    FindPrevious,
    ScrollToBottom,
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
    SettingsShown,
    ColourRolePicked(ColourRole),
    KeyboardWantedInList(OpenList),
    LayoutNameWanted,
    WorktreeNameWanted,
    WorktreeDialogDone,
    WorktreeListWanted,
    WorktreeListBack,
    NotificationsAccepted,
    UpdateWanted(UpdateRequest),
    NoticeReceived(NoticeEvent),
    AgentsAnnounced(AgentAnnouncement),
    AgentsNoLongerAsked,
    KeyboardWantedInAgentCard,
    AppearanceChanged,
    ReadyToQuit,
    ReadyToRestart,
}
