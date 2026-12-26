use omegaterm_engine::contract::agents::AgentId;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::{Layout, PaneAgent};
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::workspace::split_tree::Edge;
use omegaterm_engine::workspace::state::{Workspace, WorkspaceStep};

use super::support::{
    active_tab, beside, existing_folder, focused, new_panes, new_workspace, split,
};

fn claude(conversation: Option<&str>) -> PaneAgent {
    PaneAgent {
        agent: AgentId("claude".into()),
        launcher: "claude-personal".into(),
        conversation: conversation.map(str::to_owned),
        login_folder: None,
        background_session: None,
    }
}

fn with_agent(workspace: &Workspace, pane: PaneId, agent: &PaneAgent) -> Workspace {
    workspace
        .with_pane_folder(pane, existing_folder())
        .with_pane_agent(pane, Some(agent.clone()))
}

fn workspace_with(agent: &PaneAgent) -> Workspace {
    let workspace = new_workspace();
    with_agent(&workspace, focused(&workspace), agent)
}

fn started_agents(step: &WorkspaceStep) -> Vec<Option<PaneAgent>> {
    step.panes_to_start
        .iter()
        .map(|launch| launch.resumed_agent.clone())
        .collect()
}

fn agents_in(layout: &Layout) -> Vec<Option<PaneAgent>> {
    layout
        .tabs
        .iter()
        .flat_map(|tab| tab.splits.panes())
        .map(|pane| pane.agent.clone())
        .collect()
}

#[test]
fn a_restored_pane_resumes_its_agent_and_remembers_it() {
    let agent = claude(Some("one"));
    let saved = workspace_with(&agent);

    let restored = Workspace::restore(saved.layout(), new_panes());

    assert_eq!(started_agents(&restored), [Some(agent.clone())]);
    assert_eq!(agents_in(restored.workspace.layout()), [Some(agent)]);
}

#[test]
fn a_conversation_is_continued_in_one_pane_only() {
    let first = workspace_with(&claude(Some("one")));
    let opened = first.open_tab(&ShellId::Zsh, None).workspace;
    let twice = with_agent(&opened, focused(&opened), &claude(Some("one")));

    let restored = Workspace::restore(twice.layout(), new_panes());

    assert_eq!(started_agents(&restored), [Some(claude(Some("one"))), None]);
}

#[test]
fn agents_without_a_conversation_all_start_again() {
    let first = workspace_with(&claude(None));
    let opened = first.open_tab(&ShellId::Zsh, None).workspace;
    let twice = with_agent(&opened, focused(&opened), &claude(None));

    let restored = Workspace::restore(twice.layout(), new_panes());

    assert_eq!(
        started_agents(&restored),
        [Some(claude(None)), Some(claude(None))]
    );
}

#[test]
fn an_agent_is_not_resumed_when_its_folder_is_gone() {
    let workspace = workspace_with(&claude(Some("one")));
    let moved = workspace.with_pane_folder(focused(&workspace), "a/folder/that/is/gone".into());

    let restored = Workspace::restore(moved.layout(), new_panes());

    assert_eq!(started_agents(&restored), [None]);
}

#[test]
fn splits_and_copies_start_without_the_agent() {
    let workspace = workspace_with(&claude(Some("one")));
    let grouped = workspace.with_new_group();
    let pane = focused(&workspace);

    let split = workspace.split_pane(beside(pane, Edge::Right)).unwrap();
    let copied = workspace.duplicate_tab(active_tab(&workspace));

    assert_eq!(started_agents(&split), [None]);
    assert_eq!(started_agents(&copied), [None]);
    assert_eq!(agents_in(grouped.layout()), [Some(claude(Some("one")))]);
}

#[test]
fn a_reopened_tab_and_pane_resume_their_agent() {
    let agent = claude(Some("one"));
    let workspace = workspace_with(&agent);
    let pane = focused(&workspace);

    let closed_tab = workspace.close_tab(active_tab(&workspace)).workspace;
    assert_eq!(
        started_agents(&closed_tab.reopen_closed()),
        [Some(agent.clone())]
    );

    let two = split(&workspace, pane, Edge::Right);
    let closed_pane = two.close_pane(pane).workspace;
    assert_eq!(started_agents(&closed_pane.reopen_closed()), [Some(agent)]);
}

#[test]
fn a_reopened_pane_leaves_a_conversation_that_is_open_elsewhere() {
    let workspace = workspace_with(&claude(Some("one")));
    let pane = focused(&workspace);
    let two = split(&workspace, pane, Edge::Right);
    let other = focused(&two);

    let closed = two.close_pane(pane).workspace;
    let continued = with_agent(&closed, other, &claude(Some("one")));

    assert_eq!(started_agents(&continued.reopen_closed()), [None]);
}

#[test]
fn layouts_can_be_compared_without_their_agents() {
    let workspace = workspace_with(&claude(Some("one")));
    let later = workspace.with_pane_agent(focused(&workspace), Some(claude(Some("two"))));

    assert_ne!(workspace.layout(), later.layout());
    assert_eq!(
        workspace.layout().without_agents(),
        later.layout().without_agents()
    );
    assert_eq!(agents_in(&later.layout().without_agents()), [None]);
}

#[test]
fn a_loaded_layout_starts_without_agents() {
    let workspace = workspace_with(&claude(Some("one")));

    let loaded = new_workspace().with_layout_loaded(workspace.layout());
    let added = new_workspace().with_tabs_added(workspace.layout());

    assert_eq!(started_agents(&loaded), [None]);
    assert_eq!(started_agents(&added), [None]);
}

#[test]
fn layouts_have_the_same_content_whatever_their_agents_are() {
    let workspace = workspace_with(&claude(Some("one")));
    let without = workspace.with_pane_agent(focused(&workspace), None);

    assert!(workspace.layout().has_same_content_as(without.layout()));
    assert!(workspace.layout().has_same_arrangement_as(without.layout()));
}

#[test]
fn a_pane_that_only_shows_a_background_agent_is_known() {
    let ordinary = workspace_with(&claude(Some("one")));
    let attached = workspace_with(&PaneAgent {
        background_session: Some("job-1".into()),
        ..claude(Some("one"))
    });

    assert!(!ordinary.shows_background_agent(focused(&ordinary)));
    assert!(attached.shows_background_agent(focused(&attached)));
}
