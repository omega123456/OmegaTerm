use crate::application::pane_state::PaneState;
use crate::application::state::Application;

pub(super) fn task_name(pane: &PaneState, tab_name: &str, application: &Application) -> String {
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
