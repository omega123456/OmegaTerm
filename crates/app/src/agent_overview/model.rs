use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::identifiers::{PaneId, TabId};

use crate::application::pane_state::{PART_SEPARATOR, PaneState, short_folder};
use crate::application::state::Application;
use crate::application::whereabouts::Whereabouts;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum StatusFilter {
    #[default]
    All,
    NeedsYou,
    Working,
    Finished,
}

impl StatusFilter {
    pub const ALL: [Self; 4] = [Self::All, Self::NeedsYou, Self::Working, Self::Finished];

    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::NeedsYou => "Needs you",
            Self::Working => "Working",
            Self::Finished => "Finished",
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::All => "overview-filter-all",
            Self::NeedsYou => "overview-filter-needs-you",
            Self::Working => "overview-filter-working",
            Self::Finished => "overview-filter-finished",
        }
    }

    pub const fn position(self) -> usize {
        match self {
            Self::All => 0,
            Self::NeedsYou => 1,
            Self::Working => 2,
            Self::Finished => 3,
        }
    }

    pub const fn includes(self, status: AgentStatus) -> bool {
        match self {
            Self::All => true,
            Self::NeedsYou => matches!(status, AgentStatus::NeedsYou | AgentStatus::MayBeWaiting),
            Self::Working => matches!(status, AgentStatus::Working),
            Self::Finished => {
                matches!(
                    status,
                    AgentStatus::Failed | AgentStatus::Done | AgentStatus::Stopped
                )
            }
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::All => Self::NeedsYou,
            Self::NeedsYou => Self::Working,
            Self::Working => Self::Finished,
            Self::Finished => Self::All,
        }
    }

    pub const fn previous(self) -> Self {
        match self {
            Self::All => Self::Finished,
            Self::NeedsYou => Self::All,
            Self::Working => Self::NeedsYou,
            Self::Finished => Self::Working,
        }
    }
}

#[derive(Clone, Eq, Hash, PartialEq)]
enum ProjectId {
    Repository(PathBuf),
    LocalFolder(PathBuf),
    FolderElsewhere { place: String, folder: String },
    Tab(TabId),
}

#[derive(Clone)]
pub(super) struct AgentItem {
    pub pane: PaneId,
    pub task: String,
    pub tab_name: String,
    pub project: String,
    pub project_label: String,
    project_id: ProjectId,
}

#[derive(Default)]
pub(super) struct AgentList {
    pub items: Vec<AgentItem>,
    pub matches: Vec<PaneId>,
    pub selected: Option<PaneId>,
    pub filter: StatusFilter,
    pinned_in_filter: Vec<PaneId>,
    last_query: String,
    has_opened: bool,
}

pub(super) enum Movement {
    Up,
    Down,
    First,
    Last,
}

impl ProjectId {
    fn of(pane: &PaneState, tab: TabId) -> Self {
        let place = Whereabouts::of(pane);
        if let Some(repository) = pane.repository.as_ref().filter(|_| !place.is_elsewhere()) {
            return Self::Repository(repository.main_folder.clone());
        }
        if pane.project.is_none() {
            return Self::Tab(tab);
        }
        if place.is_elsewhere() {
            return Self::elsewhere(pane, &place, tab);
        }
        Self::LocalFolder(pane.folder.clone())
    }

    fn elsewhere(pane: &PaneState, place: &Whereabouts, tab: TabId) -> Self {
        let Some(folder) = &pane.shown_folder else {
            return Self::Tab(tab);
        };
        Self::FolderElsewhere {
            place: place.full_name(),
            folder: folder.to_string(),
        }
    }

    fn detail(&self, application: &Application) -> Option<String> {
        match self {
            Self::Repository(folder) | Self::LocalFolder(folder) => {
                Some(short_folder(folder, application.home()))
            }
            Self::FolderElsewhere { place, folder } => {
                Some(format!("{place}{PART_SEPARATOR}{folder}"))
            }
            Self::Tab(_) => None,
        }
    }
}

impl AgentItem {
    fn of(application: &Application, pane_id: PaneId) -> Option<Self> {
        let pane = application.pane(pane_id).filter(|pane| pane.has_agent())?;
        let tab = application.workspace().tab_holding(pane_id)?;
        let project = pane
            .repository
            .as_ref()
            .map(|place| place.project.as_str())
            .or(pane.project.as_deref())
            .unwrap_or(&tab.name);
        let task = task_name(pane, &tab.name, application);
        Some(Self {
            pane: pane_id,
            task,
            tab_name: tab.name.clone(),
            project: project.to_owned(),
            project_label: project.to_owned(),
            project_id: ProjectId::of(pane, tab.id),
        })
    }

    fn matches(&self, application: &Application, query: &str) -> bool {
        if query.is_empty() {
            return true;
        }
        let Some(pane) = application.pane(self.pane) else {
            return false;
        };
        let Some(report) = &pane.agent else {
            return false;
        };
        let parts = [
            self.task.as_str(),
            self.tab_name.as_str(),
            report.agent.name.as_str(),
            report.agent.id.0.as_str(),
            self.project_label.as_str(),
            pane.branch.as_deref().unwrap_or_default(),
            report.status.label(),
        ];
        parts.join(" ").to_lowercase().contains(query)
    }
}

impl AgentList {
    pub fn updated(&self, application: &Application, query: &str) -> Self {
        let mut items: Vec<AgentItem> = application
            .workspace()
            .all_panes()
            .into_iter()
            .filter_map(|pane| AgentItem::of(application, pane))
            .collect();
        name_duplicate_projects(&mut items, application);
        self.order_items(&mut items, application);
        let pinned_in_filter = self.updated_filter_members(&items, application);
        let normalized_query = query.trim().to_lowercase();
        let criteria = ActiveCriteria {
            pinned: &pinned_in_filter,
            query: &normalized_query,
        };
        let matches = matching_panes(&items, &criteria, application);
        let query_changed = self.has_opened && normalized_query != self.last_query;
        let selected = match query_changed {
            true => matches.first().copied(),
            false => self
                .selection_in(&matches)
                .or_else(|| matches.first().copied()),
        };
        Self {
            items,
            matches,
            selected,
            filter: self.filter,
            pinned_in_filter,
            last_query: normalized_query,
            has_opened: true,
        }
    }

    pub fn with_filter(&self, filter: StatusFilter, application: &Application) -> Self {
        let pinned_in_filter: Vec<PaneId> = self
            .items
            .iter()
            .map(|item| item.pane)
            .filter(|pane| filter.includes(pane_status(application, *pane)))
            .collect();
        let criteria = ActiveCriteria {
            pinned: &pinned_in_filter,
            query: &self.last_query,
        };
        let matches = matching_panes(&self.items, &criteria, application);
        let selected = self
            .selected
            .filter(|pane| matches.contains(pane))
            .or_else(|| matches.first().copied());
        Self {
            items: self.items.clone(),
            matches,
            selected,
            filter,
            pinned_in_filter,
            last_query: self.last_query.clone(),
            has_opened: self.has_opened,
        }
    }

    pub fn count_for(&self, filter: StatusFilter, application: &Application) -> usize {
        self.items
            .iter()
            .filter(|item| filter.includes(pane_status(application, item.pane)))
            .count()
    }

    pub fn item(&self, pane: PaneId) -> Option<&AgentItem> {
        self.items.iter().find(|item| item.pane == pane)
    }

    pub fn selected_pane(&self) -> Option<PaneId> {
        self.selected.or_else(|| self.matches.first().copied())
    }

    pub fn selected_position(&self) -> Option<usize> {
        let selected = self.selected_pane()?;
        self.matches.iter().position(|pane| *pane == selected)
    }

    pub fn moved_to(&self, movement: Movement) -> Option<PaneId> {
        let last = self.matches.len().checked_sub(1)?;
        let selected = rank_of(&self.matches, |pane| Some(*pane) == self.selected_pane());
        let rank = match movement {
            Movement::Up => selected.saturating_sub(1),
            Movement::Down => (selected + 1).min(last),
            Movement::First => 0,
            Movement::Last => last,
        };
        self.matches.get(rank).copied()
    }

    fn order_items(&self, items: &mut [AgentItem], application: &Application) {
        if !self.has_opened {
            items.sort_by_key(|item| pane_status(application, item.pane));
            return;
        }
        items.sort_by_key(|item| rank_of(&self.items, |old| old.pane == item.pane));
    }

    fn updated_filter_members(
        &self,
        items: &[AgentItem],
        application: &Application,
    ) -> Vec<PaneId> {
        if self.filter == StatusFilter::All {
            return items.iter().map(|item| item.pane).collect();
        }
        items
            .iter()
            .map(|item| item.pane)
            .filter(|pane| self.stays_in_filter(*pane, application))
            .collect()
    }

    fn stays_in_filter(&self, pane: PaneId, application: &Application) -> bool {
        if self.pinned_in_filter.contains(&pane) {
            return true;
        }
        let is_new = !self.items.iter().any(|old| old.pane == pane);
        is_new && self.filter.includes(pane_status(application, pane))
    }

    fn selection_in(&self, matches: &[PaneId]) -> Option<PaneId> {
        let old_selection = self.selected?;
        if matches.contains(&old_selection) {
            return Some(old_selection);
        }
        let old_rank = rank_of(&self.matches, |pane| *pane == old_selection);
        self.matches
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, pane)| matches.contains(pane))
            .min_by_key(|(rank, _)| (rank.abs_diff(old_rank), *rank < old_rank))
            .map(|(_, pane)| pane)
    }
}

struct ActiveCriteria<'a> {
    pinned: &'a [PaneId],
    query: &'a str,
}

fn matching_panes(
    items: &[AgentItem],
    criteria: &ActiveCriteria<'_>,
    application: &Application,
) -> Vec<PaneId> {
    items
        .iter()
        .filter(|item| {
            criteria.pinned.contains(&item.pane) && item.matches(application, criteria.query)
        })
        .map(|item| item.pane)
        .collect()
}

fn pane_status(application: &Application, pane: PaneId) -> AgentStatus {
    application
        .pane(pane)
        .map_or(AgentStatus::Idle, PaneState::status)
}

fn task_name(pane: &PaneState, tab_name: &str, application: &Application) -> String {
    let Some(report) = &pane.agent else {
        return tab_name.to_owned();
    };
    let candidate = report
        .current_action
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty());
    let usable = candidate.filter(|title| !repeats_agent_or_place(title, pane, application));
    if let Some(title) = usable {
        return title.to_owned();
    }
    if !tab_name.is_empty() {
        return tab_name.to_owned();
    }
    report.agent.name.clone()
}

fn repeats_agent_or_place(title: &str, pane: &PaneState, application: &Application) -> bool {
    let Some(report) = &pane.agent else {
        return false;
    };
    let repository_project = pane.repository.as_ref().map(|place| place.project.as_str());
    let folder = pane.short_folder(application.home());
    let repeated = [
        Some(report.agent.name.as_str()),
        Some(report.agent.id.0.as_str()),
        repository_project,
        pane.project.as_deref(),
        pane.worktree().map(String::as_str),
        Some(folder.as_str()),
    ];
    repeated
        .into_iter()
        .flatten()
        .any(|name| title.eq_ignore_ascii_case(name))
}

fn rank_of<Item>(items: &[Item], matches: impl FnMut(&Item) -> bool) -> usize {
    items.iter().position(matches).unwrap_or(items.len())
}

fn name_duplicate_projects(items: &mut [AgentItem], application: &Application) {
    let mut places_by_name: HashMap<String, HashSet<ProjectId>> = HashMap::new();
    for item in items.iter() {
        places_by_name
            .entry(item.project.clone())
            .or_default()
            .insert(item.project_id.clone());
    }
    for item in items {
        let is_duplicate = places_by_name
            .get(&item.project)
            .is_some_and(|places| places.len() > 1);
        let Some(detail) = item.project_id.detail(application).filter(|_| is_duplicate) else {
            continue;
        };
        item.project_label = format!("{}{PART_SEPARATOR}{detail}", item.project);
    }
}
