use std::path::PathBuf;

use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::workspace::reopening::ClosedPart;
use omegaterm_engine::workspace::split_tree::Edge;

use super::support::{
    active_panes, active_splits, active_tab, beside, existing_folder, focused, last_group,
    new_workspace, split, tab_called, tab_names, with_named_tabs,
};

#[test]
fn a_closed_pane_comes_back_to_its_place_with_a_fresh_shell() {
    let first = new_workspace().open_tab(&ShellId::Fish, None).workspace;
    let left = focused(&first);
    let in_folder = first.with_pane_folder(left, existing_folder());
    let workspace = split(&in_folder, left, Edge::Right).with_divider_moved(left, Edge::Right);
    let right = focused(&workspace);

    let closed = workspace.close_pane(left);
    assert_eq!(closed.panes_to_stop, [left]);
    assert_eq!(active_panes(&closed.workspace), [right]);
    let part = closed.workspace.just_closed().unwrap();
    assert_eq!(part, ClosedPart::Pane(left));
    assert_eq!(part.message(), "Pane closed");

    let reopened = closed.workspace.reopen_closed();
    let launch = &reopened.panes_to_start[0];
    assert_eq!(launch.shell, ShellId::Fish);
    assert_eq!(launch.folder, existing_folder());
    assert_ne!(launch.pane, left);
    assert_eq!(active_panes(&reopened.workspace), [launch.pane, right]);
    assert_eq!(focused(&reopened.workspace), launch.pane);
    assert_eq!(
        active_splits(&reopened.workspace).area_of(right),
        active_splits(&workspace).area_of(right)
    );
}

#[test]
fn a_folder_change_in_the_meantime_is_no_change_of_the_layout() {
    let first = new_workspace();
    let left = focused(&first);
    let workspace = split(&first, left, Edge::Right);
    let right = focused(&workspace);

    let changed = workspace
        .close_pane(left)
        .workspace
        .with_pane_folder(right, existing_folder());
    let reopened = changed.reopen_closed().workspace;

    assert_eq!(active_panes(&reopened)[1], right);
    assert_eq!(reopened.pane(right).unwrap().folder, existing_folder());
}

#[test]
fn a_pane_opens_beside_the_focused_one_when_the_layout_changed() {
    let first = new_workspace();
    let left = focused(&first);
    let two = split(&first, left, Edge::Right);
    let right = focused(&two);

    let changed = split(&two.close_pane(left).workspace, right, Edge::Bottom);
    let below = focused(&changed);
    let reopened = changed.reopen_closed().workspace;

    let fresh = focused(&reopened);
    assert_eq!(active_panes(&reopened), [right, below, fresh]);
    assert_eq!(
        active_splits(&reopened).neighbour_of(below, Edge::Right),
        Some(fresh)
    );
}

#[test]
fn a_pane_whose_tab_is_gone_comes_back_as_a_tab() {
    let tabs = with_named_tabs(&["one", "two"]);
    let target = focused(&tabs.with_shown_tab(tab_called(&tabs, "one")));
    let remaining = focused(&tabs);
    let workspace = split(&tabs, remaining, Edge::Right);

    let closed = workspace.close_pane(focused(&workspace)).workspace;
    let moved = closed
        .with_pane_moved(remaining, beside(target, Edge::Right))
        .unwrap();
    let reopened = moved.reopen_closed().workspace;

    assert_eq!(tab_names(&reopened), ["one", "two"]);
    assert_eq!(active_panes(&reopened).len(), 1);
    assert_eq!(reopened.active_tab().unwrap().name, "two");
}

#[test]
fn a_closed_tab_comes_back_to_its_place_and_group() {
    let tabs = with_named_tabs(&["one", "two", "three"]);
    let two = tab_called(&tabs, "two");
    let grouped = tabs.with_tab_in_new_group(two);
    let grouped =
        grouped.with_tab_in_group(tab_called(&grouped, "one"), Some(last_group(&grouped)));
    let shown = grouped.with_shown_tab(two);
    let workspace = split(&shown, focused(&shown), Edge::Bottom);

    let closed = workspace.close_tab(two);
    assert_eq!(closed.panes_to_stop.len(), 2);
    assert_eq!(
        closed.workspace.just_closed().unwrap().message(),
        "Tab closed"
    );

    let reopened = closed.workspace.reopen_closed();
    assert_eq!(tab_names(&reopened.workspace), ["one", "two", "three"]);
    assert_eq!(active_tab(&reopened.workspace), two);
    assert_eq!(reopened.panes_to_start.len(), 2);
    assert_eq!(
        reopened.workspace.active_group(),
        grouped.tab(two).unwrap().group
    );
    assert_eq!(
        focused(&reopened.workspace),
        active_panes(&reopened.workspace)[1]
    );
}

#[test]
fn a_tab_whose_group_is_gone_comes_back_without_one() {
    let tabs = with_named_tabs(&["one", "two"]);
    let two = tab_called(&tabs, "two");
    let grouped = tabs.with_tab_in_new_group(two);

    let without_group = grouped
        .close_tab(two)
        .workspace
        .without_group(last_group(&grouped));
    let reopened = without_group.reopen_closed().workspace;

    assert_eq!(reopened.active_tab().unwrap().name, "two");
    assert_eq!(reopened.active_group(), None);
}

#[test]
fn closing_the_only_pane_closes_the_tab() {
    let tabs = with_named_tabs(&["one", "two"]);

    let closed = tabs.close_pane(focused(&tabs)).workspace;

    assert_eq!(closed.just_closed(), Some(ClosedPart::WholeTab));
    assert_eq!(tab_names(&closed), ["one"]);
    assert_eq!(tab_names(&closed.reopen_closed().workspace), ["one", "two"]);
}

#[test]
fn something_closed_comes_back_only_once() {
    let tabs = with_named_tabs(&["one", "two"]);
    let reopened = tabs.close_pane(focused(&tabs)).workspace.reopen_closed();

    let again = reopened.workspace.reopen_closed();

    assert_eq!(again.workspace, reopened.workspace);
    assert!(again.panes_to_start.is_empty());
}

#[test]
fn closing_the_focused_pane_focuses_the_one_before_it() {
    let first = new_workspace();
    let left = focused(&first);
    let two = split(&first, left, Edge::Right);
    let middle = focused(&two);
    let three = split(&two, middle, Edge::Right);
    let right = focused(&three);

    assert_eq!(focused(&three.close_pane(right).workspace), middle);
    let at_left = three.with_focused_pane(left);
    assert_eq!(focused(&at_left.close_pane(left).workspace), middle);
    assert_eq!(focused(&at_left.close_pane(right).workspace), left);
}

#[test]
fn the_folders_that_are_gone_are_known_before_reopening() {
    let first = new_workspace();
    assert!(first.missing_folders_of_closed().is_empty());
    let left = focused(&first);
    let workspace = split(&first, left, Edge::Right);
    let right = focused(&workspace);
    let gone = PathBuf::from("a/folder/that/is/gone");
    let moved = workspace.with_pane_folder(right, gone.clone());

    let without_right = moved.close_pane(right).workspace;
    let gone = [gone];
    assert_eq!(without_right.missing_folders_of_closed(), gone);
    let without_left = moved.close_pane(left).workspace;
    assert!(without_left.missing_folders_of_closed().is_empty());
    let without_tab = moved.close_tab(active_tab(&moved)).workspace;
    assert_eq!(without_tab.missing_folders_of_closed(), gone);
}

#[test]
fn panes_closed_for_good_leave_the_earlier_closed_tab_to_reopen() {
    let tabs = with_named_tabs(&["one", "two", "three"]);
    let after_closing = tabs.close_tab(active_tab(&tabs)).workspace;
    let kept = focused(&after_closing);
    let workspace = split(&after_closing, kept, Edge::Right);
    let panes = workspace.all_panes();
    let others: Vec<PaneId> = panes.into_iter().filter(|pane| *pane != kept).collect();

    let step = workspace.close_for_good(&others);

    assert_eq!(step.panes_to_stop, others);
    assert_eq!(step.workspace.all_panes(), [kept]);
    assert_eq!(focused(&step.workspace), kept);
    assert_eq!(step.workspace.just_closed(), Some(ClosedPart::WholeTab));
}

#[test]
fn closing_every_pane_for_good_opens_a_fresh_tab() {
    let workspace = new_workspace();
    let pane = focused(&workspace);

    let step = workspace.close_for_good(&[pane]);

    assert_eq!(step.panes_to_start.len(), 1);
    assert_ne!(focused(&step.workspace), pane);
    assert_eq!(step.workspace.just_closed(), None);
}
