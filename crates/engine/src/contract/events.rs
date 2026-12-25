use std::path::PathBuf;
use std::sync::Arc;

use super::activity::{FinishedCommand, PaneActivity};
use super::agent_hooks::AgentHook;
use super::agents::{AgentReport, Progress};
use super::identifiers::PaneId;
use super::layout::{OwnColours, PaneAgent};
use super::notices::NoticeEvent;
use super::problems::{Problem, SettingsProblem};
use super::remembered_state::RememberedState;
use super::remote::{ServerName, ShownFolder};
use super::settings::{Settings, UndoStep};
use super::shells::{CommandLineKind, ShellDescription};
use super::snapshot::{Link, PaneSnapshot};

pub type EventReceiver = Arc<dyn Fn(Event) + Send + Sync>;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Pane { pane: PaneId, event: PaneEvent },
    AllPanesStopped,
    ShellsFound(Vec<ShellDescription>),
    HistoryImported { entries: usize },
    Notice(NoticeEvent),
    SettingsChanged(Arc<Settings>),
    RememberedStateChanged(RememberedState),
    SettingsProblemsChanged(Vec<SettingsProblem>),
    OwnColoursRestored(OwnColours),
    NextUndoChanged(Option<UndoStep>),
    ProblemFound(Problem),
    AgentHooksChanged(Vec<AgentHook>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum PaneEvent {
    ScreenChanged(Arc<PaneSnapshot>),
    TitleChanged(String),
    FolderChanged(PathBuf),
    BranchChanged(Option<String>),
    ProjectChanged(Option<String>),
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
}
