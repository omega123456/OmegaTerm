use std::path::PathBuf;
use std::sync::Arc;

use super::activity::{FinishedCommand, PaneActivity};
use super::agent_hooks::AgentHook;
use super::agents::{AgentReport, Progress};
use super::background_agents::BackgroundAgent;
use super::identifiers::PaneId;
use super::layout::{OwnColours, PaneAgent};
use super::notices::NoticeEvent;
use super::problems::{Problem, SettingsProblem};
use super::project_commands::ProjectCommandsEvent;
use super::remembered_state::RememberedState;
use super::remote::{LoginNotice, ServerName, ServerSplit, ShownFolder};
use super::settings::{Settings, UndoStep};
use super::shells::{CommandLineKind, ShellDescription};
use super::snapshot::{Link, PaneSnapshot};
use super::stored_layouts::{SavedLayout, Snapshots};
use super::worktrees::{RefusedRepository, RepositoryPlace, WorktreeEvent, WorktreeListRound};

pub type EventReceiver = Arc<dyn Fn(Event) + Send + Sync>;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Pane {
        pane: PaneId,
        event: PaneEvent,
    },
    AllPanesStopped,
    ShellsFound(Vec<ShellDescription>),
    HistoryImported {
        entries: usize,
    },
    Notice(NoticeEvent),
    SettingsChanged(Arc<Settings>),
    RememberedStateChanged(RememberedState),
    SettingsProblemsChanged(Vec<SettingsProblem>),
    OwnColoursRestored(OwnColours),
    NextUndoChanged(Option<UndoStep>),
    ProblemFound(Problem),
    LayoutsChanged(Vec<SavedLayout>),
    SnapshotsChanged(Snapshots),
    Worktrees(WorktreeEvent),
    AgentHooksChanged(Vec<AgentHook>),
    BackgroundAgentsChanged(Vec<BackgroundAgent>),
    WorktreeListAnswer {
        round: WorktreeListRound,
        answer: WorktreeEvent,
    },
    ProjectCommands(ProjectCommandsEvent),
}

#[derive(Clone, Debug, PartialEq)]
pub enum PaneEvent {
    ScreenChanged(Arc<PaneSnapshot>),
    TitleChanged(String),
    FolderChanged(PathBuf),
    BranchChanged(Option<String>),
    ProjectChanged(Option<String>),
    RepositoryChanged(Option<RepositoryPlace>),
    RepositoryRefused(Option<RefusedRepository>),
    ActivityChanged(PaneActivity),
    CommandFinished(FinishedCommand),
    ProgressChanged(Option<Progress>),
    AgentChanged(Option<AgentReport>),
    BellRang,
    SelectionCopied(String),
    LinkFound(Option<Link>),
    ServerChanged(Option<ServerName>),
    ShownFolderChanged(Option<ShownFolder>),
    CommandLineChanged(CommandLineKind),
    Closed,
    ResumableAgentChanged(Option<PaneAgent>),
    AgentWorktreeChanged(Option<AgentWorktree>),
    ServerSplitChanged(Option<ServerSplit>),
    LoginNoticeChanged(Option<LoginNotice>),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgentWorktree {
    pub name: String,
    pub repository: Option<RepositoryPlace>,
}
