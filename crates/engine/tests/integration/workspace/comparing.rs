use std::path::PathBuf;

use omegaterm_engine::contract::layout::{Layout, SplitTree, TabIcon, WindowPlacement};
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::workspace::split_tree::Edge;
use omegaterm_engine::workspace::state::Workspace;

use super::support::{
    active_tab, focused, last_group, new_panes, new_workspace, split, tab_called, with_named_tabs,
};

fn grouped_workspace() -> Workspace {
    let tabs = with_named_tabs(&["one", "two"]);
    let grouped = tabs.with_tab_in_new_group(active_tab(&tabs));
    split(&grouped, focused(&grouped), Edge::Right)
}

fn with_other_folder(layout: &Layout) -> Layout {
    let mut changed = layout.clone();
    for tab in &mut changed.tabs {
        tab.splits = tab.splits.with_each_pane(&|pane| {
            let mut pane = pane.clone();
            pane.folder = PathBuf::from("somewhere/else");
            pane
        });
    }
    changed
}

#[test]
fn a_restored_layout_has_the_same_content_under_new_identifiers() {
    let workspace = grouped_workspace();
    let restored = Workspace::restore(workspace.layout(), new_panes()).workspace;

    assert_ne!(restored.layout(), workspace.layout());
    assert!(restored.layout().has_same_content_as(workspace.layout()));
}

#[test]
fn what_is_only_shown_differently_counts_as_the_same() {
    let workspace = grouped_workspace();
    let shown_differently = workspace
        .with_shown_tab(tab_called(&workspace, "one"))
        .with_group_folded(last_group(&workspace), true)
        .with_tab_bar_width(300.0)
        .with_window(WindowPlacement {
            left: 1.0,
            top: 2.0,
            width: 900.0,
            height: 600.0,
            is_maximised: false,
        });

    assert!(
        shown_differently
            .layout()
            .has_same_content_as(workspace.layout())
    );
}

#[test]
fn another_folder_changes_the_content_but_not_the_arrangement() {
    let layout = grouped_workspace().layout().clone();
    let moved = with_other_folder(&layout);

    assert!(!moved.has_same_content_as(&layout));
    assert!(moved.has_same_arrangement_as(&layout));
}

#[test]
fn an_automatic_name_is_not_compared_but_a_persons_name_is() {
    let workspace = new_workspace();
    let named_by_itself = workspace.with_automatic_names(|_| Some("omegaTerm".into()));
    let named_by_a_person = workspace.with_renamed_tab(active_tab(&workspace), "omegaTerm");

    assert!(
        named_by_itself
            .layout()
            .has_same_arrangement_as(workspace.layout())
    );
    assert!(
        !named_by_a_person
            .layout()
            .has_same_arrangement_as(workspace.layout())
    );
}

#[test]
fn every_visible_change_changes_the_arrangement() {
    let workspace = grouped_workspace();
    let tab = active_tab(&workspace);
    let group = last_group(&workspace);
    let changes = [
        workspace.with_tab_icon(tab, Some(TabIcon::Flask)),
        workspace.with_renamed_group(group, "Servers"),
        workspace.with_tab_in_group(tab, None),
        workspace.with_divider_moved(focused(&workspace), Edge::Left),
        split(&workspace, focused(&workspace), Edge::Bottom),
        workspace.open_tab(&ShellId::Bash, None).workspace,
        workspace.close_tab(tab).workspace,
    ];

    for changed in changes {
        assert!(
            !changed.layout().has_same_arrangement_as(workspace.layout()),
            "{changed:#?}"
        );
    }
}

#[test]
fn another_shell_changes_the_arrangement() {
    let layout = new_workspace().layout().clone();
    let mut changed = layout.clone();
    if let SplitTree::Pane(pane) = &mut changed.tabs[0].splits {
        pane.shell = ShellId::Fish;
    }

    assert!(!changed.has_same_arrangement_as(&layout));
}
