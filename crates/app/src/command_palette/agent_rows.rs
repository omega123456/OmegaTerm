use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::identifiers::PaneId;

use crate::application::state::Application;

use super::agent_projects::AgentProject;
use super::pane_rows;
use super::task_name::task_name;

#[derive(Clone, Debug)]
pub(super) struct AgentRow {
    pub pane: PaneId,
    pub name: String,
    pub project_label: String,
    status_on_joining: AgentStatus,
}

impl AgentRow {
    pub fn all_after(earlier_rows: &[Self], application: &Application) -> Vec<Self> {
        let projects = AgentProject::all_in(application);
        let (known, mut newcomers): (Vec<Self>, Vec<Self>) = projects
            .iter()
            .filter_map(|project| {
                let project_label = project.label_among(&projects, application);
                Self::joining(project.pane, project_label, application)
            })
            .partition(|row| row.is_in(earlier_rows));
        newcomers.sort_by_key(|row| row.status_on_joining);
        earlier_rows
            .iter()
            .filter_map(|earlier| earlier.refreshed_from(&known))
            .chain(newcomers)
            .collect()
    }

    fn joining(pane: PaneId, project_label: String, application: &Application) -> Option<Self> {
        let state = application.pane(pane)?;
        let tab = application.workspace().tab_holding(pane)?;
        Some(Self {
            pane,
            name: task_name(state, &tab.name, application),
            project_label,
            status_on_joining: state.status(),
        })
    }

    fn is_in(&self, rows: &[Self]) -> bool {
        rows.iter().any(|row| row.pane == self.pane)
    }

    fn refreshed_from(&self, current_rows: &[Self]) -> Option<Self> {
        let current = current_rows.iter().find(|row| row.pane == self.pane)?;
        Some(Self {
            project_label: current.project_label.clone(),
            ..self.clone()
        })
    }

    pub const fn status_of_its_heading(&self) -> AgentStatus {
        match self.status_on_joining {
            AgentStatus::MayBeWaiting => AgentStatus::NeedsYou,
            status => status,
        }
    }

    pub fn searched_texts(&self, application: &Application) -> Vec<String> {
        let report = application
            .pane(self.pane)
            .and_then(|pane| pane.agent.as_ref());
        let agent_texts = report
            .into_iter()
            .flat_map(|report| [report.agent.id.0.clone(), report.status.label().to_owned()]);
        pane_rows::searched_texts(self.pane, application)
            .into_iter()
            .chain([self.project_label.clone()])
            .chain(agent_texts)
            .collect()
    }
}
