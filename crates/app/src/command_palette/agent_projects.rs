use std::path::PathBuf;

use omegaterm_engine::contract::identifiers::{PaneId, TabId};

use crate::application::pane_state::{PART_SEPARATOR, PaneState, short_folder};
use crate::application::state::Application;
use crate::application::whereabouts::Whereabouts;

#[derive(Eq, PartialEq)]
enum ProjectPlace {
    Repository(PathBuf),
    LocalFolder(PathBuf),
    FolderElsewhere { place: String, folder: String },
    Tab(TabId),
}

pub(super) struct AgentProject {
    pub pane: PaneId,
    name: String,
    place: ProjectPlace,
}

impl ProjectPlace {
    fn of(pane: &PaneState, tab: TabId) -> Self {
        let whereabouts = Whereabouts::of(pane);
        let is_elsewhere = whereabouts.is_elsewhere();
        if let Some(repository) = pane.repository.as_ref().filter(|_| !is_elsewhere) {
            return Self::Repository(repository.main_folder.clone());
        }
        if pane.project.is_none() {
            return Self::Tab(tab);
        }
        if !is_elsewhere {
            return Self::LocalFolder(pane.folder.clone());
        }
        let Some(folder) = &pane.shown_folder else {
            return Self::Tab(tab);
        };
        Self::FolderElsewhere {
            place: whereabouts.full_name(),
            folder: folder.to_string(),
        }
    }

    fn text(&self, application: &Application) -> Option<String> {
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

impl AgentProject {
    pub fn all_in(application: &Application) -> Vec<Self> {
        application
            .workspace()
            .all_panes()
            .into_iter()
            .filter_map(|pane| Self::of(pane, application))
            .collect()
    }

    fn of(pane_id: PaneId, application: &Application) -> Option<Self> {
        let pane = application.pane(pane_id).filter(|pane| pane.has_agent())?;
        let tab = application.workspace().tab_holding(pane_id)?;
        let repository_project = pane.repository.as_ref().map(|place| &place.project);
        let name = repository_project
            .or(pane.project.as_ref())
            .unwrap_or(&tab.name);
        Some(Self {
            pane: pane_id,
            name: name.clone(),
            place: ProjectPlace::of(pane, tab.id),
        })
    }

    pub fn label_among(&self, projects: &[Self], application: &Application) -> String {
        let has_namesake = projects.iter().any(|other| self.is_namesake_of(other));
        let place = self.place.text(application).filter(|_| has_namesake);
        [Some(self.name.clone()), place]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(PART_SEPARATOR)
    }

    fn is_namesake_of(&self, other: &Self) -> bool {
        self.name == other.name && self.place != other.place
    }
}
