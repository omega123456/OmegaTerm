use std::path::PathBuf;

use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::identifiers::{PaneId, TabId};

use crate::application::pane_state::{PART_SEPARATOR, PaneState, short_folder};
use crate::application::state::Application;
use crate::application::whereabouts::Whereabouts;

#[derive(Clone, PartialEq, Eq)]
enum ProjectId {
    Repository(PathBuf),
    LocalFolder(PathBuf),
    FolderElsewhere { place: String, folder: String },
    Tab(TabId),
}

pub(super) struct Project {
    id: ProjectId,
    name: String,
    pub label: String,
    pub panes: Vec<PaneId>,
}

#[derive(Default)]
pub(super) struct AgentList {
    pub projects: Vec<Project>,
    pub matches: Vec<PaneId>,
    pub selected: Option<PaneId>,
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

impl Project {
    fn add_pane(projects: &mut Vec<Self>, application: &Application, pane_id: PaneId) {
        let Some(pane) = application.pane(pane_id).filter(|pane| pane.has_agent()) else {
            return;
        };
        let Some(tab) = application.workspace().tab_holding(pane_id) else {
            return;
        };
        let id = ProjectId::of(pane, tab.id);
        let existing = projects.iter_mut().find(|project| project.id == id);
        if let Some(project) = existing {
            project.panes.push(pane_id);
            return;
        }
        let name = pane.repository.as_ref().map(|place| &place.project);
        let name = name.or(pane.project.as_ref()).unwrap_or(&tab.name);
        projects.push(Self {
            id,
            name: name.clone(),
            label: name.clone(),
            panes: vec![pane_id],
        });
    }

    fn matching_panes<'a>(
        &'a self,
        application: &'a Application,
        query: &'a str,
    ) -> impl Iterator<Item = PaneId> + 'a {
        self.panes.iter().copied().filter(move |pane| {
            application
                .pane(*pane)
                .is_some_and(|pane| self.matches(pane, query))
        })
    }

    fn matches(&self, pane: &PaneState, query: &str) -> bool {
        if self.label.to_lowercase().contains(query) {
            return true;
        }
        pane.agent
            .as_ref()
            .is_some_and(|agent| agent.agent.name.to_lowercase().contains(query))
    }
}

impl AgentList {
    pub fn updated(&self, application: &Application, query: &str) -> Self {
        let mut projects = Vec::new();
        for pane in application.workspace().all_panes() {
            Project::add_pane(&mut projects, application, pane);
        }
        name_duplicate_projects(&mut projects, application);
        self.keep_order(&mut projects, application);
        let query = query.trim().to_lowercase();
        let matches = projects
            .iter()
            .flat_map(|project| project.matching_panes(application, &query))
            .collect::<Vec<_>>();
        let selected = self
            .selection_in(&matches)
            .or_else(|| matches.first().copied());
        Self {
            projects,
            selected,
            matches,
        }
    }

    fn keep_order(&self, projects: &mut [Project], application: &Application) {
        if self.projects.is_empty() {
            prioritise_waiting(projects, application);
            return;
        }
        projects.sort_by_key(|project| self.old_project_index(project));
        for project in projects {
            self.keep_pane_order(project);
        }
    }

    fn old_project_index(&self, project: &Project) -> usize {
        rank_of(&self.projects, |old| old.id == project.id)
    }

    fn keep_pane_order(&self, project: &mut Project) {
        let Some(previous) = self.projects.get(self.old_project_index(project)) else {
            return;
        };
        project
            .panes
            .sort_by_key(|pane| rank_of(&previous.panes, |old| old == pane));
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

    pub fn selected_pane(&self) -> Option<PaneId> {
        self.selected.or_else(|| self.matches.first().copied())
    }

    pub fn selected_position(&self) -> Option<usize> {
        let selected = self.selected_pane()?;
        self.projects
            .iter()
            .flat_map(|project| self.positions_in(project))
            .position(|pane| pane == Some(selected))
    }

    pub fn visible_panes<'a>(&'a self, project: &'a Project) -> impl Iterator<Item = PaneId> + 'a {
        project
            .panes
            .iter()
            .copied()
            .filter(|pane| self.matches.contains(pane))
    }

    fn positions_in<'a>(
        &'a self,
        project: &'a Project,
    ) -> impl Iterator<Item = Option<PaneId>> + 'a {
        let mut panes = self.visible_panes(project).map(Some).peekable();
        let heading = panes.peek().is_some().then_some(None);
        heading.into_iter().chain(panes)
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
}

fn prioritise_waiting(projects: &mut [Project], application: &Application) {
    let needs_you = |pane| {
        application
            .pane(pane)
            .is_some_and(|pane| pane.status() == AgentStatus::NeedsYou)
    };
    projects.sort_by_key(|project| !project.panes.iter().copied().any(needs_you));
    for project in projects {
        project.panes.sort_by_key(|pane| !needs_you(*pane));
    }
}

fn rank_of<Item>(items: &[Item], matches: impl FnMut(&Item) -> bool) -> usize {
    items.iter().position(matches).unwrap_or(items.len())
}

fn name_duplicate_projects(projects: &mut [Project], application: &Application) {
    let mut counts = std::collections::HashMap::new();
    for project in projects.iter() {
        *counts.entry(project.name.clone()).or_insert(0) += 1;
    }
    for project in projects {
        let is_duplicate = counts.get(&project.name).is_some_and(|count| *count > 1);
        let Some(detail) = project.id.detail(application).filter(|_| is_duplicate) else {
            continue;
        };
        project.label = format!("{}{PART_SEPARATOR}{detail}", project.name);
    }
}
