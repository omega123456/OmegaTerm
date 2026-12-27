use std::path::PathBuf;

use omegaterm_engine::contract::activity::PaneActivity;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::project_commands::{
    ProjectCommand, ProjectCommandSource, ProjectCommandsAvailability, ProjectCommandsResult,
    ProjectCommandsSnapshot, SourceNotice, SourcePlacement, ToolAvailability,
};
use omegaterm_engine::contract::shells::{CommandLineKind, Platform};
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::workspace::split_tree::{Edge, Neighbour};

use crate::application::pane_state::{PaneState, short_folder};
use crate::application::project_commands::RecentProjectCommand;
use crate::application::state::Application;

const BUSY_COMMAND_REASON: &str = "A command is already running in this pane.";
const NOT_WAITING_REASON: &str = "This pane is not waiting for a command.";
const DRAFT_REASON: &str = "Finish or clear the current command line first.";
const NO_COMMAND_LINE_REASON: &str = "This shell doesn't use omegaTerm's command line.";
const TOO_SMALL_SPLIT_REASON: &str = "This pane is too small to split.";
const RECENT_HEADER_TITLE: &str = "Used recently";
const RECENT_HEADER_DETAIL: &str = "since the app started";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Movement {
    Up,
    Down,
    First,
    Last,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct RowIdentity {
    pub source_file: PathBuf,
    pub name: String,
    pub is_recent: bool,
}

#[derive(Clone, Debug)]
pub(super) struct ListedRow {
    pub index: usize,
    pub identity: RowIdentity,
    pub command: ProjectCommand,
    pub badge: Option<String>,
    pub source_tag: Option<String>,
}

#[derive(Clone, Debug)]
pub(super) struct Section {
    pub title: String,
    pub detail: String,
    pub notices: Vec<SourceNotice>,
    pub rows: Vec<ListedRow>,
}

#[derive(Clone, Debug)]
pub(super) struct ActionAvailability {
    pub can_insert: bool,
    pub can_new_tab: bool,
    pub can_split_right: bool,
    pub can_split_down: bool,
    pub hides_new_panes: bool,
    pub reason: Option<String>,
}

#[derive(Clone, Debug)]
pub(super) struct PreviewFact {
    pub label: &'static str,
    pub value: String,
}

#[derive(Clone, Debug)]
pub(super) struct CommandPreview {
    pub invocation: String,
    pub facts: Vec<PreviewFact>,
}

#[derive(Clone, Debug, Default)]
pub(super) enum PaletteBody {
    #[default]
    Loading,
    Unavailable,
    EmptyProject,
    NoMatches,
    Sections {
        sections: Vec<Section>,
        notices: Vec<SourceNotice>,
    },
    FlatMatches {
        rows: Vec<ListedRow>,
        notices: Vec<SourceNotice>,
    },
}

#[derive(Default)]
pub(super) struct CommandList {
    pub rows: Vec<ListedRow>,
    pub selected: Option<usize>,
    pub body: PaletteBody,
    last_query: String,
    has_loaded_snapshot: bool,
}

impl CommandList {
    pub fn updated(&self, application: &Application, query: &str) -> Self {
        let normalized = query.trim().to_lowercase();
        let Some(active) = application.project_commands().active() else {
            return Self::default();
        };
        let Some(snapshot) = &active.snapshot else {
            return Self {
                last_query: normalized,
                ..Self::default()
            };
        };
        match &snapshot.availability {
            ProjectCommandsAvailability::Unavailable(_) => Self {
                body: PaletteBody::Unavailable,
                last_query: normalized,
                has_loaded_snapshot: true,
                ..Self::default()
            },
            ProjectCommandsAvailability::Available(result) => self.updated_with_result(
                ResultInput {
                    application,
                    snapshot,
                    result,
                },
                normalized,
            ),
        }
    }

    fn updated_with_result(&self, input: ResultInput<'_>, normalized: String) -> Self {
        let built = match normalized.is_empty() {
            true => build_unfiltered(input.application, input.snapshot, input.result),
            false => build_filtered(input.result, &normalized),
        };
        let query_changed = self.has_loaded_snapshot && normalized != self.last_query;
        let selected = match query_changed {
            true => (!built.rows.is_empty()).then_some(0),
            false => self.keep_selection(&built.rows),
        };
        Self {
            rows: built.rows,
            selected,
            body: built.body,
            last_query: normalized,
            has_loaded_snapshot: true,
        }
    }

    fn keep_selection(&self, next_rows: &[ListedRow]) -> Option<usize> {
        if next_rows.is_empty() {
            return None;
        }
        let previous = self
            .selected
            .and_then(|index| self.rows.get(index))
            .map(|row| &row.identity);
        previous
            .and_then(|identity| next_rows.iter().position(|row| &row.identity == identity))
            .or(Some(0))
    }

    pub fn selected_row(&self) -> Option<&ListedRow> {
        let index = self.selected.unwrap_or(0);
        self.rows.get(index)
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.selected_row().map(|row| row.index)
    }

    pub fn selected_scroll_position(&self) -> Option<usize> {
        let selected = self.selected_index()?;
        if selected == 0 {
            return Some(0);
        }
        match &self.body {
            PaletteBody::Sections { sections, notices } => {
                section_scroll_position(sections, notices.len(), selected)
            }
            PaletteBody::FlatMatches { notices, .. } => Some(notices.len() + selected),
            PaletteBody::Loading
            | PaletteBody::Unavailable
            | PaletteBody::EmptyProject
            | PaletteBody::NoMatches => None,
        }
    }

    pub fn moved_to(&self, movement: Movement) -> Option<usize> {
        let count = self.rows.len();
        if count == 0 {
            return None;
        }
        let current = self.selected.unwrap_or(0).min(count - 1);
        let next = match movement {
            Movement::Up => (current + count - 1) % count,
            Movement::Down => (current + 1) % count,
            Movement::First => 0,
            Movement::Last => count - 1,
        };
        Some(next)
    }

    pub fn announcement(&self) -> String {
        match &self.body {
            PaletteBody::Loading => "Reading project commands".into(),
            PaletteBody::Unavailable => "Not available in this pane".into(),
            PaletteBody::EmptyProject => "No commands in this project".into(),
            PaletteBody::NoMatches => "No command matches".into(),
            PaletteBody::Sections { .. } | PaletteBody::FlatMatches { .. } => {
                self.selection_announcement()
            }
        }
    }

    fn selection_announcement(&self) -> String {
        let count = self.rows.len();
        let Some(row) = self.selected_row() else {
            return format!("{count} commands");
        };
        let position = row.index + 1;
        let safety = match row.command.is_safe_name {
            true => "",
            false => ", unsafe name",
        };
        format!(
            "{}, {}{safety}, {position} of {count} commands",
            row.command.name, row.command.source_label
        )
    }
}

struct ResultInput<'input> {
    application: &'input Application,
    snapshot: &'input ProjectCommandsSnapshot,
    result: &'input ProjectCommandsResult,
}

fn section_scroll_position(
    sections: &[Section],
    leading_items: usize,
    selected: usize,
) -> Option<usize> {
    let mut position = leading_items;
    sections.iter().find_map(|section| {
        let row_start = position + 1 + section.notices.len();
        position = row_start + section.rows.len();
        section
            .rows
            .iter()
            .position(|row| row.index == selected)
            .map(|offset| row_start + offset)
    })
}

#[derive(Clone, Copy)]
enum RowKind {
    Recent,
    Section,
    Filtered,
}

struct BuiltList {
    rows: Vec<ListedRow>,
    body: PaletteBody,
}

fn build_unfiltered(
    application: &Application,
    snapshot: &ProjectCommandsSnapshot,
    result: &ProjectCommandsResult,
) -> BuiltList {
    let primary_sources: Vec<&ProjectCommandSource> = result
        .sources
        .iter()
        .filter(|source| !source.placement.is_search_only())
        .collect();
    if primary_sources.is_empty() && result.notices.is_empty() {
        return BuiltList {
            rows: Vec::new(),
            body: PaletteBody::EmptyProject,
        };
    }
    let mut rows = Vec::new();
    let mut sections = Vec::new();
    let recents = application
        .project_commands()
        .recents_for(&snapshot.project_root);
    if let Some(recent_section) = build_recent_section(recents, &result.sources, &mut rows) {
        sections.push(recent_section);
    }
    for source in primary_sources {
        sections.push(build_source_section(source, &mut rows));
    }
    BuiltList {
        rows,
        body: PaletteBody::Sections {
            sections,
            notices: result.notices.clone(),
        },
    }
}

fn build_recent_section(
    recents: &[RecentProjectCommand],
    sources: &[ProjectCommandSource],
    all_rows: &mut Vec<ListedRow>,
) -> Option<Section> {
    let mut section_rows = Vec::new();
    for recent in recents {
        let Some(command) = resolve_recent(recent, sources) else {
            continue;
        };
        let row = make_listed_row(all_rows.len(), command.clone(), RowKind::Recent);
        all_rows.push(row.clone());
        section_rows.push(row);
    }
    (!section_rows.is_empty()).then(|| Section {
        title: RECENT_HEADER_TITLE.into(),
        detail: RECENT_HEADER_DETAIL.into(),
        notices: Vec::new(),
        rows: section_rows,
    })
}

fn resolve_recent<'source>(
    recent: &RecentProjectCommand,
    sources: &'source [ProjectCommandSource],
) -> Option<&'source ProjectCommand> {
    sources
        .iter()
        .flat_map(|source| &source.commands)
        .find(|command| command.source_file == recent.source_file && command.name == recent.name)
}

fn build_source_section(source: &ProjectCommandSource, all_rows: &mut Vec<ListedRow>) -> Section {
    let mut section_rows = Vec::new();
    for command in &source.commands {
        let row = make_listed_row(all_rows.len(), command.clone(), RowKind::Section);
        all_rows.push(row.clone());
        section_rows.push(row);
    }
    Section {
        title: source.label.clone(),
        detail: source_detail(source),
        notices: source.notices.clone(),
        rows: section_rows,
    }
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

fn build_filtered(result: &ProjectCommandsResult, query: &str) -> BuiltList {
    let mut ranked: Vec<(u8, usize, ProjectCommand)> = result
        .sources
        .iter()
        .flat_map(|source| &source.commands)
        .enumerate()
        .filter_map(|(order, command)| {
            let score = match_rank(command, query)?;
            Some((score, order, command.clone()))
        })
        .collect();
    ranked.sort_by_key(|(score, order, _)| (*score, *order));
    if ranked.is_empty() {
        return BuiltList {
            rows: Vec::new(),
            body: PaletteBody::NoMatches,
        };
    }
    let rows: Vec<ListedRow> = ranked
        .into_iter()
        .enumerate()
        .map(|(index, (_, _, command))| make_listed_row(index, command, RowKind::Filtered))
        .collect();
    BuiltList {
        rows: rows.clone(),
        body: PaletteBody::FlatMatches {
            rows,
            notices: result.notices.clone(),
        },
    }
}

fn match_rank(command: &ProjectCommand, query: &str) -> Option<u8> {
    let name = command.name.to_lowercase();
    if name.starts_with(query) {
        return Some(0);
    }
    if name.contains(query) {
        return Some(1);
    }
    let secondary_matches = contains_query(command.subtitle.as_deref(), query)
        || contains_query(command.definition.as_deref(), query)
        || contains_query(command.insert_invocation.as_deref(), query)
        || contains_query(command.launch_invocation.as_deref(), query)
        || command.source_label.to_lowercase().contains(query);
    secondary_matches.then_some(2)
}

fn contains_query(text: Option<&str>, query: &str) -> bool {
    text.is_some_and(|value| value.to_lowercase().contains(query))
}

fn make_listed_row(index: usize, command: ProjectCommand, kind: RowKind) -> ListedRow {
    let badge = row_badge(&command);
    let source_tag = matches!(kind, RowKind::Filtered).then(|| filtered_source_tag(&command));
    ListedRow {
        index,
        identity: RowIdentity {
            source_file: command.source_file.clone(),
            name: command.name.clone(),
            is_recent: matches!(kind, RowKind::Recent),
        },
        command,
        badge,
        source_tag,
    }
}

fn row_badge(command: &ProjectCommand) -> Option<String> {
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

fn filtered_source_tag(command: &ProjectCommand) -> String {
    if command.placement.is_search_only() {
        return command
            .source_label
            .strip_suffix("/package.json")
            .unwrap_or(&command.source_label)
            .to_owned();
    }
    command.source_kind.program().to_owned()
}

pub(super) fn action_availability(
    application: &Application,
    pane_id: PaneId,
    command: &ProjectCommand,
) -> ActionAvailability {
    let has_required_args = !command.required_arguments.is_empty();
    let can_new_tab = command.is_safe_name && command.launch_invocation.is_some();
    let can_split_right = can_new_tab
        && application.has_room_beside(Neighbour {
            pane: pane_id,
            edge: Edge::Right,
        });
    let can_split_down = can_new_tab
        && application.has_room_beside(Neighbour {
            pane: pane_id,
            edge: Edge::Bottom,
        });
    let pane_reason = pane_insert_blocker(application, pane_id);
    let insert_reason = pane_reason.or_else(|| command.insert_disabled_reason.clone());
    let can_insert =
        command.is_safe_name && command.insert_invocation.is_some() && insert_reason.is_none();
    let split_reason = (can_new_tab && (!can_split_right || !can_split_down))
        .then(|| TOO_SMALL_SPLIT_REASON.to_owned());
    ActionAvailability {
        can_insert,
        can_new_tab,
        can_split_right,
        can_split_down,
        hides_new_panes: has_required_args,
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

pub(super) fn preview_for(
    command: &ProjectCommand,
    application: &Application,
) -> Option<CommandPreview> {
    let invocation = command
        .insert_invocation
        .clone()
        .or_else(|| command.launch_invocation.clone())?;
    let mut facts = Vec::new();
    if let Some(before) = &command.before_hook {
        facts.push(PreviewFact {
            label: "Before",
            value: format!("{}: {}", before.name, before.body),
        });
    }
    if let Some(definition) = &command.definition {
        facts.push(PreviewFact {
            label: "Runs",
            value: definition.clone(),
        });
    }
    if let Some(after) = &command.after_hook {
        facts.push(PreviewFact {
            label: "After",
            value: format!("{}: {}", after.name, after.body),
        });
    }
    if !command.required_arguments.is_empty() {
        facts.push(PreviewFact {
            label: "Needs",
            value: command.required_arguments.join(", "),
        });
    }
    facts.push(PreviewFact {
        label: "In",
        value: short_folder(&command.working_folder, application.home()),
    });
    if let Some(launch) = &command.launch_invocation
        && launch != &invocation
    {
        facts.push(PreviewFact {
            label: "New pane",
            value: launch.clone(),
        });
    }
    if command.tool_availability == ToolAvailability::Missing {
        facts.push(PreviewFact {
            label: "Hint",
            value: format!(
                "{} was not found on this computer",
                command.source_kind.program()
            ),
        });
    }
    Some(CommandPreview { invocation, facts })
}

pub(super) fn key_label(application: &Application, action: ShortcutAction) -> String {
    application
        .shortcuts()
        .keys_for(action)
        .map(|keys| short_key_text(keys.text(application.platform()), application.platform()))
        .unwrap_or_default()
}

pub(super) fn enter_key_label(platform: Platform) -> &'static str {
    match platform {
        Platform::Mac => "↵",
        Platform::Windows => "Enter",
    }
}

pub(super) fn new_tab_key_label(platform: Platform) -> &'static str {
    match platform {
        Platform::Mac => "⌘↵",
        Platform::Windows => "Ctrl+Enter",
    }
}

fn short_key_text(text: String, platform: Platform) -> String {
    if platform != Platform::Mac {
        return text;
    }
    let parts: Vec<&str> = text.split('+').collect();
    let has_ctrl = parts.contains(&"Ctrl");
    let has_option = parts.contains(&"Option");
    let has_shift = parts.contains(&"Shift");
    let has_cmd = parts.contains(&"Cmd");
    let key = parts.last().copied().unwrap_or_default();
    let mut formatted = String::new();
    if has_ctrl {
        formatted.push('⌃');
    }
    if has_option {
        formatted.push('⌥');
    }
    if has_shift {
        formatted.push('⇧');
    }
    if has_cmd {
        formatted.push('⌘');
    }
    formatted.push_str(key);
    formatted
}
