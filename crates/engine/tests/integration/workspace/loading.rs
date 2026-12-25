use omegaterm_engine::contract::layout::{Layout, SplitTree, TabBarMode, WindowPlacement};
use omegaterm_engine::contract::stored_layouts::StoredLayoutId;
use omegaterm_engine::workspace::split_tree::Edge;
use omegaterm_engine::workspace::state::Workspace;

use super::support::{
    active_tab, focused, home, last_group, new_workspace, split, tab_called, tab_names,
    with_named_tabs,
};

const PLACEMENT: WindowPlacement = WindowPlacement {
    left: 10.0,
    top: 20.0,
    width: 1000.0,
    height: 700.0,
    is_maximised: false,
};

fn saved_layout() -> Layout {
    let tabs = with_named_tabs(&["server", "client"]);
    let grouped = tabs.with_tab_in_new_group(tab_called(&tabs, "server"));
    split(&grouped, focused(&grouped), Edge::Right)
        .with_tab_bar_mode(TabBarMode::Icons)
        .layout()
        .clone()
}

fn open_workspace() -> Workspace {
    with_named_tabs(&["one", "two"]).with_window(PLACEMENT)
}

#[test]
fn loading_replaces_every_pane_but_keeps_the_window_and_the_tab_bar() {
    let open = open_workspace();
    let saved = saved_layout();

    let step = open.with_layout_loaded(&saved);

    assert_eq!(step.panes_to_stop, open.all_panes());
    assert_eq!(step.panes_to_start.len(), 3);
    assert_eq!(tab_names(&step.workspace), ["server", "client"]);
    assert_eq!(step.workspace.layout().window, Some(PLACEMENT));
    assert_eq!(step.workspace.layout().tab_bar, open.layout().tab_bar);
    assert!(step.workspace.layout().has_same_content_as(&saved));
}

#[test]
fn loading_the_same_layout_twice_never_reuses_a_pane() {
    let saved = saved_layout();
    let first = open_workspace().with_layout_loaded(&saved).workspace;

    let second = first.with_layout_loaded(&saved);

    let started = second.workspace.all_panes();
    assert!(started.iter().all(|pane| !first.all_panes().contains(pane)));
}

#[test]
fn a_loaded_pane_whose_folder_is_gone_starts_in_the_home_folder() {
    let mut saved = new_workspace().layout().clone();
    if let SplitTree::Pane(pane) = &mut saved.tabs[0].splits {
        pane.folder = "a/folder/that/is/gone".into();
    }

    let step = open_workspace().with_layout_loaded(&saved);

    assert_eq!(step.panes_to_start[0].folder, home());
}

#[test]
fn an_empty_layout_still_opens_one_tab() {
    let step = open_workspace().with_layout_loaded(&Layout::default());

    assert_eq!(step.panes_to_start.len(), 1);
    assert_eq!(step.workspace.layout().tabs.len(), 1);
}

#[test]
fn added_tabs_join_the_open_ones_and_stop_nothing() {
    let open = open_workspace();

    let step = open.with_tabs_added(&saved_layout());

    assert!(step.panes_to_stop.is_empty());
    assert_eq!(step.panes_to_start.len(), 3);
    assert_eq!(
        tab_names(&step.workspace),
        ["server", "one", "two", "client"]
    );
    let shown = step.workspace.active_tab().unwrap();
    assert_eq!(shown.name, "server");
}

#[test]
fn adding_the_same_layout_twice_keeps_its_groups_apart() {
    let once = open_workspace().with_tabs_added(&saved_layout()).workspace;

    let twice = once.with_tabs_added(&saved_layout()).workspace;

    let groups = &twice.layout().groups;
    assert_eq!(groups.len(), 2);
    assert_ne!(groups[0].id, groups[1].id);
    assert_eq!(twice.tabs_in_group(Some(groups[1].id)).len(), 1);
}

#[test]
fn adding_an_empty_layout_changes_nothing() {
    let open = open_workspace();

    let step = open.with_tabs_added(&Layout::default());

    assert_eq!(step.workspace, open);
    assert!(step.panes_to_start.is_empty());
}

#[test]
fn added_tabs_can_be_taken_away_again() {
    let open = open_workspace();
    let added = open.with_tabs_added(&saved_layout()).workspace;

    let step = added.without_added(&added.parts_added_since(&open));

    assert_eq!(step.panes_to_stop.len(), 3);
    assert_eq!(tab_names(&step.workspace), ["one", "two"]);
    assert!(step.workspace.layout().groups.is_empty());
}

#[test]
fn a_group_that_got_another_tab_stays_when_the_added_tabs_go() {
    let open = open_workspace();
    let added = open.with_tabs_added(&saved_layout()).workspace;
    let parts = added.parts_added_since(&open);
    let group = last_group(&added);
    let used = added.with_tab_in_group(active_tab(&open), Some(group));

    let step = used.without_added(&parts);

    assert_eq!(step.workspace.tabs_in_group(Some(group)).len(), 1);
}

#[test]
fn a_workspace_remembers_which_layout_it_was_loaded_from() {
    let layout = StoredLayoutId::from_file_name("morning-review");
    let loaded = open_workspace().with_loaded_from(Some(&layout));
    let restored = Workspace::restore(loaded.layout(), super::support::new_panes()).workspace;

    assert_eq!(restored.layout().loaded_from, Some(layout));
    assert_eq!(loaded.with_loaded_from(None).layout().loaded_from, None);
}
