use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::application::command_palette::RecentChoice;
use crate::application::state::Application;

use super::action_rows::offered_actions;
use super::agent_rows::AgentRow;
use super::rows::{PaneRow, RowContent, RowIdentity};

#[derive(Clone, Debug, Default)]
pub(super) struct OpeningOrder {
    source_pane: Option<PaneId>,
    agents: Vec<AgentRow>,
    panes: Vec<PaneRow>,
    waiting_panes: Vec<PaneId>,
    recent_choices: Vec<RecentChoice>,
    unusable_actions: Vec<ShortcutAction>,
}

impl OpeningOrder {
    pub fn of(application: &Application) -> Self {
        let source_pane = application.pane_below_the_palette();
        let unusable_actions = offered_actions().filter(|action| {
            let availability = application.availability_of(*action, source_pane);
            !availability.is_available()
        });
        let is_waiting =
            |pane: &PaneId| application.status_of(*pane) == Some(AgentStatus::NeedsYou);
        let order = Self {
            source_pane,
            agents: Vec::new(),
            panes: Vec::new(),
            waiting_panes: application
                .panes_by_last_visit()
                .into_iter()
                .filter(is_waiting)
                .collect(),
            recent_choices: application.recent_choices().to_vec(),
            unusable_actions: unusable_actions.collect(),
        };
        order.following(application)
    }

    pub fn following(&self, application: &Application) -> Self {
        let is_open = |row: &&PaneRow| application.workspace().pane(row.pane).is_some();
        let is_known = |pane: &PaneId| self.panes.iter().any(|row| row.pane == *pane);
        let new_rows = application
            .panes_by_last_visit()
            .into_iter()
            .filter(|pane| Some(*pane) != self.source_pane && !is_known(pane))
            .filter_map(|pane| PaneRow::of(pane, application));
        let known_rows = self.panes.iter().filter(is_open).cloned();
        Self {
            agents: AgentRow::all_after(&self.agents, application),
            panes: known_rows.chain(new_rows).collect(),
            ..self.clone()
        }
    }

    pub const fn source_pane(&self) -> Option<PaneId> {
        self.source_pane
    }

    pub fn agents(&self) -> &[AgentRow] {
        &self.agents
    }

    pub fn panes(&self) -> &[PaneRow] {
        &self.panes
    }

    pub fn recent_choices(&self) -> &[RecentChoice] {
        &self.recent_choices
    }

    pub fn was_waiting(&self, row: &PaneRow) -> bool {
        self.waiting_panes.contains(&row.pane)
    }

    pub fn was_usable(&self, content: &RowContent) -> bool {
        match content {
            RowContent::Agent(_) | RowContent::Pane(_) | RowContent::PaletteOnly(_) => true,
            RowContent::Action(row) => !self.unusable_actions.contains(&row.action),
            RowContent::ProjectCommand(command) => command.is_safe_name,
        }
    }

    pub fn was_used_recently(&self, content: &RowContent) -> bool {
        let choice = match content.identity() {
            RowIdentity::Pane(_) => return false,
            RowIdentity::Action(action) => RecentChoice::Action(action),
            RowIdentity::PaletteOnly(action) => RecentChoice::PaletteOnly(action),
            RowIdentity::ProjectCommand(command) => RecentChoice::ProjectCommand(command),
        };
        self.recent_choices.contains(&choice)
    }
}
