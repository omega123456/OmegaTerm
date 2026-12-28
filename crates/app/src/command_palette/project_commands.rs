use omegaterm_engine::contract::activity::PaneActivity;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::project_commands::{
    ProjectCommand, ProjectCommandSource, ProjectCommandsAvailability, ProjectCommandsResult,
    SourcePlacement,
};
use omegaterm_engine::contract::shells::CommandLineKind;
use omegaterm_engine::workspace::split_tree::{Edge, Neighbour};

use crate::application::pane_state::PaneState;
use crate::application::state::Application;

use super::choice::Choice;
use super::rows::{PaletteRow, RowContent};
use super::sections::{Heading, Section};

const BUSY_COMMAND_REASON: &str = "A command is already running in this pane.";
const NOT_WAITING_REASON: &str = "This pane is not waiting for a command.";
const DRAFT_REASON: &str = "Finish or clear the current command line first.";
const NO_COMMAND_LINE_REASON: &str = "This shell doesn't use omegaTerm's command line.";
const TOO_SMALL_SPLIT_REASON: &str = "This pane is too small to split.";

#[derive(Clone, Debug)]
pub(super) struct CommandAvailability {
    pub can_insert: bool,
    pub can_new_tab: bool,
    pub can_split_right: bool,
    pub can_split_down: bool,
    pub hides_new_panes: bool,
    pub reason: Option<String>,
}

impl CommandAvailability {
    pub const fn allows(&self, choice: Choice) -> bool {
        match choice {
            Choice::Usual => self.can_insert,
            Choice::NewTab => self.can_new_tab,
            Choice::SplitRight => self.can_split_right,
            Choice::SplitDown => self.can_split_down,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum KnownCommands<'known> {
    BeingRead,
    Unavailable,
    Read(&'known ProjectCommandsResult),
}

impl<'known> KnownCommands<'known> {
    pub fn of(application: &'known Application) -> Self {
        let Some(active) = application.project_commands().active() else {
            return Self::Unavailable;
        };
        let Some(snapshot) = &active.snapshot else {
            return Self::BeingRead;
        };
        match &snapshot.availability {
            ProjectCommandsAvailability::Unavailable(_) => Self::Unavailable,
            ProjectCommandsAvailability::Available(result) => Self::Read(result),
        }
    }

    pub const fn result(self) -> Option<&'known ProjectCommandsResult> {
        match self {
            Self::BeingRead | Self::Unavailable => None,
            Self::Read(result) => Some(result),
        }
    }

    pub fn sources(self) -> &'known [ProjectCommandSource] {
        self.result().map_or(&[], |result| &result.sources)
    }

    pub fn all(self) -> impl Iterator<Item = &'known ProjectCommand> {
        self.sources().iter().flat_map(|source| &source.commands)
    }

    pub fn listed(self) -> impl Iterator<Item = &'known ProjectCommand> {
        self.listed_sources().flat_map(|source| &source.commands)
    }

    pub fn listed_sources(self) -> impl Iterator<Item = &'known ProjectCommandSource> {
        self.sources()
            .iter()
            .filter(|source| !source.placement.is_search_only())
    }
}

pub(super) fn section_of_source(source: &ProjectCommandSource) -> Section {
    let rows = source.commands.iter().map(RowContent::command);
    Section {
        heading: Some(Heading {
            title: source.label.clone(),
            detail: source_detail(source),
        }),
        notices: source.notices.clone(),
        rows: rows.map(PaletteRow::listed).collect(),
    }
}

pub(super) fn related_texts(command: &ProjectCommand) -> Vec<String> {
    [
        &command.subtitle,
        &command.definition,
        &command.insert_invocation,
        &command.launch_invocation,
    ]
    .into_iter()
    .flatten()
    .chain([&command.source_label])
    .cloned()
    .collect()
}

fn source_detail(source: &ProjectCommandSource) -> String {
    if source.commands.is_empty() {
        return String::new();
    }
    match source.placement {
        SourcePlacement::CurrentFolder => format!(
            "{}, {}",
            source.kind.program(),
            command_count_label(source.commands.len())
        ),
        SourcePlacement::NearestAncestor => "nearest folder".into(),
        SourcePlacement::RepositoryRoot => "repository root".into(),
        SourcePlacement::WorkspacePackage => source.kind.program().into(),
    }
}

fn command_count_label(count: usize) -> String {
    if count == 1 {
        return "1 command".into();
    }
    format!("{count} commands")
}

pub(super) fn row_badge(command: &ProjectCommand) -> Option<String> {
    if !command.is_safe_name {
        return Some("unsafe name".into());
    }
    if !command.required_arguments.is_empty() {
        return Some("takes arguments".into());
    }
    let hook_count =
        usize::from(command.before_hook.is_some()) + usize::from(command.after_hook.is_some());
    match hook_count {
        1 => Some("+1 script".into()),
        2 => Some("+2 scripts".into()),
        _ => None,
    }
}

pub(super) fn source_tag(command: &ProjectCommand) -> String {
    if command.placement.is_search_only() {
        return command
            .source_label
            .strip_suffix("/package.json")
            .unwrap_or(&command.source_label)
            .to_owned();
    }
    command.source_kind.program().to_owned()
}

pub(super) fn command_availability(
    application: &Application,
    pane: PaneId,
    command: &ProjectCommand,
) -> CommandAvailability {
    let has_room = |edge| application.has_room_beside(Neighbour { pane, edge });
    let can_new_tab = command.is_safe_name && command.launch_invocation.is_some();
    let can_split_right = can_new_tab && has_room(Edge::Right);
    let can_split_down = can_new_tab && has_room(Edge::Bottom);
    let insert_reason =
        pane_insert_blocker(application, pane).or_else(|| command.insert_disabled_reason.clone());
    let can_insert =
        command.is_safe_name && command.insert_invocation.is_some() && insert_reason.is_none();
    let has_room_for_all = can_split_right && can_split_down;
    let split_reason =
        (can_new_tab && !has_room_for_all).then(|| TOO_SMALL_SPLIT_REASON.to_owned());
    CommandAvailability {
        can_insert,
        can_new_tab,
        can_split_right,
        can_split_down,
        hides_new_panes: !command.required_arguments.is_empty(),
        reason: insert_reason.or(split_reason),
    }
}

fn pane_insert_blocker(application: &Application, pane_id: PaneId) -> Option<String> {
    let pane = application.pane(pane_id)?;
    if let Some(agent) = &pane.agent {
        return Some(format!("{} is using this pane.", agent.agent.name));
    }
    if let Some(activity_reason) = activity_blocker(pane) {
        return Some(activity_reason.into());
    }
    if pane.command_line != CommandLineKind::HiddenFish {
        return Some(NO_COMMAND_LINE_REASON.into());
    }
    let has_draft = application
        .project_commands()
        .active()
        .and_then(|active| active.snapshot.as_ref())
        .is_some_and(|snapshot| snapshot.has_draft);
    has_draft.then(|| DRAFT_REASON.into())
}

fn activity_blocker(pane: &PaneState) -> Option<&'static str> {
    match &pane.activity {
        PaneActivity::Running(_) => Some(BUSY_COMMAND_REASON),
        PaneActivity::Starting | PaneActivity::Ended(_) => Some(NOT_WAITING_REASON),
        PaneActivity::WaitingForCommand => None,
    }
}
