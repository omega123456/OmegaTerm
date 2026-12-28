use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::identifiers::PaneId;

use crate::agent_overview::task_name;
use crate::application::pane_state::{PART_SEPARATOR, PaneState};
use crate::application::state::Application;

use super::rows::PaneRow;

pub(super) const RUNNING_LABEL: &str = "Running";

impl PaneRow {
    pub fn of(pane: PaneId, application: &Application) -> Option<Self> {
        let state = application.pane(pane)?;
        let tab = application.workspace().tab_holding(pane)?;
        if state.has_agent() {
            let name = task_name(state, &tab.name, application);
            return Some(Self { pane, name });
        }
        let name = match tab.splits.has_several_panes() {
            true => format!("{}{PART_SEPARATOR}{}", tab.name, state.title()),
            false => tab.name.clone(),
        };
        Some(Self { pane, name })
    }
}

pub(super) fn searched_texts(pane: PaneId, application: &Application) -> Vec<String> {
    let texts = application
        .pane(pane)
        .map(|state| state.searched_texts(application.home()));
    let tab_name = application
        .workspace()
        .tab_holding(pane)
        .map(|tab| tab.name.clone());
    texts.into_iter().flatten().chain(tab_name).collect()
}

pub(super) fn status_label(pane: &PaneState) -> Option<&'static str> {
    match pane.status() {
        AgentStatus::Idle => None,
        AgentStatus::Working if !pane.has_agent() => Some(RUNNING_LABEL),
        status => Some(status.label()),
    }
}
