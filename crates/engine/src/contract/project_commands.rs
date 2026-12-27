use std::path::PathBuf;
use std::sync::Arc;

use super::identifiers::PaneId;
use super::shells::{PaneLaunch, ShellId};
use super::snapshot::PaneSize;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ProjectCommandsRound(pub u64);

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum PackageManager {
    Pnpm,
    Npm,
    Yarn,
    Bun,
}

impl PackageManager {
    pub const fn program(self) -> &'static str {
        match self {
            Self::Pnpm => "pnpm",
            Self::Npm => "npm",
            Self::Yarn => "yarn",
            Self::Bun => "bun",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ProjectCommandSourceKind {
    PackageJson(PackageManager),
    Makefile,
    Justfile,
    CargoConfig,
}

impl ProjectCommandSourceKind {
    pub const fn program(self) -> &'static str {
        match self {
            Self::PackageJson(manager) => manager.program(),
            Self::Makefile => "make",
            Self::Justfile => "just",
            Self::CargoConfig => "cargo",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum SourcePlacement {
    CurrentFolder,
    NearestAncestor,
    RepositoryRoot,
    WorkspacePackage,
}

impl SourcePlacement {
    pub const fn is_search_only(self) -> bool {
        matches!(self, Self::WorkspacePackage)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SourceNoticeKind {
    Unreadable,
    Partial,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceNotice {
    pub kind: SourceNoticeKind,
    pub message: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScriptHook {
    pub name: String,
    pub body: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ToolAvailability {
    Available,
    Missing,
    Unknown,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectCommand {
    pub name: String,
    pub is_safe_name: bool,
    pub source_file: PathBuf,
    pub source_label: String,
    pub working_folder: PathBuf,
    pub source_kind: ProjectCommandSourceKind,
    pub placement: SourcePlacement,
    pub subtitle: Option<String>,
    pub definition: Option<String>,
    pub before_hook: Option<ScriptHook>,
    pub after_hook: Option<ScriptHook>,
    pub required_arguments: Vec<String>,
    pub insert_invocation: Option<String>,
    pub insert_disabled_reason: Option<String>,
    pub launch_invocation: Option<String>,
    pub tool_availability: ToolAvailability,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectCommandSource {
    pub file: PathBuf,
    pub label: String,
    pub working_folder: PathBuf,
    pub kind: ProjectCommandSourceKind,
    pub placement: SourcePlacement,
    pub notices: Vec<SourceNotice>,
    pub commands: Vec<ProjectCommand>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnavailableReason {
    RemoteServer,
    Wsl,
    SwitchedUser,
    NetworkLocation,
    NoLocalFolder,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ProjectCommandsResult {
    pub sources: Vec<ProjectCommandSource>,
    pub notices: Vec<SourceNotice>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProjectCommandsAvailability {
    Unavailable(UnavailableReason),
    Available(ProjectCommandsResult),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectCommandsSnapshot {
    pub pane: PaneId,
    pub shell: ShellId,
    pub folder: PathBuf,
    pub project_root: PathBuf,
    pub has_draft: bool,
    pub availability: ProjectCommandsAvailability,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectCommandsQuery {
    pub round: ProjectCommandsRound,
    pub pane: PaneId,
    pub shell: ShellId,
    pub folder: PathBuf,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InsertProjectCommand {
    pub pane: PaneId,
    pub expected_shell: ShellId,
    pub expected_folder: PathBuf,
    pub command: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InsertRefusalReason {
    PaneNotFound,
    PaneChanged,
    PaneBusy,
    DraftPresent,
    NoEditableCommandLine,
    UnsafeCommand,
}

impl InsertRefusalReason {
    pub const fn message(self) -> &'static str {
        match self {
            Self::PaneNotFound => "That pane is no longer open.",
            Self::PaneChanged => "This pane changed before the command could be put on the line.",
            Self::PaneBusy => "This pane is busy and can't take a command right now.",
            Self::DraftPresent => "Finish or clear the current command line first.",
            Self::NoEditableCommandLine => "This shell doesn't use omegaTerm's command line.",
            Self::UnsafeCommand => "This command can't be put on the command line.",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LaunchProjectCommand {
    pub launch: PaneLaunch,
    pub size: PaneSize,
    pub command: String,
    pub expected_folder: PathBuf,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LaunchNotRunReason {
    ReadinessUncertain,
    WrongFolder,
}

impl LaunchNotRunReason {
    pub const fn message(self) -> &'static str {
        match self {
            Self::ReadinessUncertain => {
                "The new shell did not report a ready prompt, so the command was not run."
            }
            Self::WrongFolder => {
                "The new shell opened in a different folder, so the command was not run."
            }
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProjectCommandsRequest {
    Read(ProjectCommandsQuery),
    StopReading,
    Insert(InsertProjectCommand),
    OpenPane(LaunchProjectCommand),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ProjectCommandsEvent {
    Read {
        round: ProjectCommandsRound,
        snapshot: Arc<ProjectCommandsSnapshot>,
    },
    InsertRefused {
        pane: PaneId,
        reason: InsertRefusalReason,
    },
    LaunchNotRun {
        pane: PaneId,
        reason: LaunchNotRunReason,
    },
}
