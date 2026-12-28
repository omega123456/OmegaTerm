use std::sync::Arc;

use super::agent_hooks::AgentHookRequest;
use super::colours::ColourPalette;
use super::identifiers::PaneId;
use super::input::{KeyPress, KeyboardLayout, MouseInput, Paste, WheelTurn};
use super::layout::Layout;
use super::notices::NoticeRequest;
use super::project_commands::ProjectCommandsRequest;
use super::remembered_state::RememberRequest;
use super::remote::RepeatableLogin;
use super::settings::SettingsRequest;
use super::shells::PaneLaunch;
use super::snapshot::{GridPoint, PaneSize};
use super::stored_layouts::{LayoutsRequest, SnapshotsRequest};
use super::worktrees::WorktreeRequest;

#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    OpenPane { launch: PaneLaunch, size: PaneSize },
    ClosePane(PaneId),
    StopAllPanes,
    Pane { pane: PaneId, request: PaneRequest },
    ReportVisiblePanes(VisiblePanes),
    UseKeyboardLayout(KeyboardLayout),
    FindShells,
    ImportHistory,
    Settings(SettingsRequest),
    Notices(NoticeRequest),
    Remember(RememberRequest),
    AgentHooks(AgentHookRequest),
    SaveLayout(Layout),
    Layouts(LayoutsRequest),
    Snapshots(SnapshotsRequest),
    Worktrees(WorktreeRequest),
    ProjectCommands(ProjectCommandsRequest),
    OpenPaneOnServer(ServerPaneLaunch),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ServerPaneLaunch {
    pub launch: PaneLaunch,
    pub size: PaneSize,
    pub login: RepeatableLogin,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PaneRequest {
    PressKey(KeyPress),
    TypeText(String),
    Paste(Paste),
    UseMouse(MouseInput),
    ChangeFocus { is_focused: bool },
    Resize(PaneSize),
    Scroll(ScrollMove),
    Search(SearchRequest),
    Select(SelectionRequest),
    CopySelection,
    ChooseCompletion(usize),
    FindLink(GridPoint),
    UseColours(Arc<ColourPalette>),
    TurnWheel(WheelTurn),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct VisiblePanes {
    pub panes: Vec<PaneId>,
    pub is_app_in_front: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScrollMove {
    LinesUp(usize),
    LinesDown(usize),
    PageUp,
    PageDown,
    ToTop,
    ToBottom,
    ToLinesBelow(usize),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SearchRequest {
    Start(String),
    GoToNext,
    GoToPrevious,
    Stop,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SelectionUnit {
    Character,
    Word,
    Line,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SelectionRequest {
    Start {
        point: GridPoint,
        unit: SelectionUnit,
    },
    ExtendTo(GridPoint),
    Clear,
}
