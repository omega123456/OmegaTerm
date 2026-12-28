use std::time::Instant;

use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::elapsed::elapsed_text;

use crate::application::pane_state::PaneState;
use crate::application::state::Application;

const PART_SEPARATOR: &str = " · ";

fn status_text(pane: &PaneState, application: &Application) -> String {
    let status = pane.status();
    if status == AgentStatus::Idle {
        return idle_text(pane, application);
    }
    [
        Some(status_label(pane)),
        pane.percentage()
            .map(|percentage| format!("{}%", percentage.value())),
        Some(time_in_status(pane)),
        current_action(pane),
    ]
    .into_iter()
    .flatten()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(PART_SEPARATOR)
}

fn idle_text(pane: &PaneState, application: &Application) -> String {
    if let Some(worktree) = pane.shown_worktree() {
        return worktree.note();
    }
    if pane.is_agent_without_place() {
        return pane.status().label().into();
    }
    if let Some(place) = &pane.agent_worktree {
        return place.name.clone();
    }
    pane.place(application.home())
}

fn status_label(pane: &PaneState) -> String {
    if pane.agent.is_some() {
        return pane.status().label().into();
    }
    pane.title()
}

fn current_action(pane: &PaneState) -> Option<String> {
    let agent = pane.agent.as_ref()?;
    let is_working = agent.status == AgentStatus::Working;
    agent.current_action.clone().filter(|_| is_working)
}

pub fn time_in_status(pane: &PaneState) -> String {
    pane.status_since()
        .map(|since| elapsed_text(Instant::now().saturating_duration_since(since)))
        .unwrap_or_default()
}

pub fn tab_subtitle(panes: &[&PaneState], application: &Application) -> String {
    let Some(urgent) = panes.iter().min_by_key(|pane| pane.status()) else {
        return String::new();
    };
    let text = status_text(urgent, application);
    if panes.len() == 1 {
        return text;
    }
    if urgent.status() == AgentStatus::Idle {
        return format!("{} panes", panes.len());
    }
    if urgent.has_server_in_title() {
        return text;
    }
    format!("{}: {text}", urgent.title())
}
