use omegaterm_engine::contract::identifiers::TabId;
use omegaterm_engine::contract::layout::TabIcon;
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::workspace::split_tree::Edge;
use omegaterm_engine::workspace::tabs::Step;

use super::support::{
    active_panes, active_tab, existing_folder, focused, home, last_group, new_workspace, split,
    tab_called, tab_names, with_named_tabs,
};

const UNKNOWN: TabId = TabId::from_number(u64::MAX);

#[test]
fn a_new_tab_is_named_after_its_shell_and_starts_in_the_home_folder() {
    let step = new_workspace().open_tab(&ShellId::PowerShell7, None);

    let launch = &step.panes_to_start[0];
    assert_eq!(launch.shell, ShellId::PowerShell7);
    assert_eq!(launch.folder, home());
    assert_eq!(step.workspace.active_tab().unwrap().name, "PowerShell 7");
    assert_eq!(focused(&step.workspace), launch.pane);
}

#[test]
fn a_new_agent_tab_runs_claude_in_the_focused_folder_and_group() {
    let workspace = new_workspace();
    let grouped = workspace.with_tab_in_new_group(active_tab(&workspace));
    let in_folder = grouped.with_pane_folder(focused(&grouped), existing_folder());

    let step = in_folder.open_agent_tab();

    let launch = &step.panes_to_start[0];
    assert_eq!(launch.first_command.as_deref(), Some("claude"));
    assert_eq!(launch.folder, existing_folder());
    assert_eq!(launch.shell, ShellId::Zsh);
    assert_eq!(step.workspace.active_group(), grouped.active_group());
}

#[test]
fn a_duplicated_tab_follows_the_original_with_fresh_panes() {
    let tabs = with_named_tabs(&["one", "two"]);
    let one = tab_called(&tabs, "one");
    let shown = tabs
        .with_shown_tab(one)
        .with_tab_icon(one, Some(TabIcon::Flask))
        .with_panes_listed(one, true);
    let original = split(&shown, focused(&shown), Edge::Right);

    let step = original.duplicate_tab(one);

    assert_eq!(tab_names(&step.workspace), ["one", "one copy", "two"]);
    let copy = step.workspace.active_tab().unwrap();
    assert_eq!(copy.icon, Some(TabIcon::Flask));
    assert!(copy.lists_panes);
    assert_eq!(copy.focused_pane, copy.splits.pane_ids()[1]);
    assert_eq!(
        step.panes_to_start
            .iter()
            .map(|launch| launch.pane)
            .collect::<Vec<_>>(),
        active_panes(&step.workspace)
    );
    assert!(
        active_panes(&original)
            .iter()
            .all(|pane| !copy.splits.contains(*pane))
    );
}

#[test]
fn neighbour_tabs_follow_the_shown_order_and_wrap_around() {
    let tabs = with_named_tabs(&["loose", "grouped", "last"]);
    let grouped = tabs.with_tab_in_new_group(tab_called(&tabs, "grouped"));
    assert_eq!(tab_names(&grouped), ["grouped", "loose", "last"]);
    let at_last = grouped.with_shown_tab(tab_called(&grouped, "last"));

    let after_last = at_last.with_neighbour_tab_shown(Step::Forward);
    assert_eq!(after_last.active_tab().unwrap().name, "grouped");
    let before_first = after_last.with_neighbour_tab_shown(Step::Back);
    assert_eq!(before_first.active_tab().unwrap().name, "last");
    let one_back = before_first.with_neighbour_tab_shown(Step::Back);
    assert_eq!(one_back.active_tab().unwrap().name, "loose");
}

#[test]
fn a_tab_is_renamed_but_never_to_nothing() {
    let workspace = new_workspace();
    let tab = active_tab(&workspace);

    let renamed = workspace.with_renamed_tab(tab, "  Build  ");

    assert_eq!(tab_names(&renamed), ["Build"]);
    assert_eq!(renamed.with_renamed_tab(tab, "   "), renamed);
}

#[test]
fn a_tab_dropped_on_another_goes_before_it_and_joins_its_group() {
    let tabs = with_named_tabs(&["one", "two", "three"]);
    let grouped = tabs.with_tab_in_new_group(tab_called(&tabs, "two"));
    let three = tab_called(&grouped, "three");

    let moved = grouped.with_tab_before(three, tab_called(&grouped, "two"));

    assert_eq!(tab_names(&moved), ["three", "two", "one"]);
    assert_eq!(moved.tab(three).unwrap().group, Some(last_group(&moved)));
    assert_eq!(moved.with_tab_before(three, three), moved);
}

#[test]
fn a_tab_moves_up_and_down_among_the_tabs_of_its_group() {
    let tabs = with_named_tabs(&["one", "grouped", "two"]);
    let tabs = tabs.with_tab_in_new_group(tab_called(&tabs, "grouped"));
    let two = tab_called(&tabs, "two");

    let up = tabs.with_nudged_tab(two, Step::Back);

    assert_eq!(tab_names(&up), ["grouped", "two", "one"]);
    assert_eq!(up.with_nudged_tab(two, Step::Back), up);
    assert_eq!(up.with_nudged_tab(two, Step::Forward), tabs);
    assert_eq!(tabs.with_nudged_tab(two, Step::Forward), tabs);
}

#[test]
fn closing_the_last_tab_opens_a_new_one() {
    let workspace = new_workspace();
    let closed_pane = focused(&workspace);

    let step = workspace.close_tab(active_tab(&workspace));

    assert_eq!(step.panes_to_stop, [closed_pane]);
    assert_eq!(step.panes_to_start.len(), 1);
    assert_eq!(tab_names(&step.workspace), ["Terminal"]);
    assert_eq!(focused(&step.workspace), step.panes_to_start[0].pane);
}

#[test]
fn closing_a_tab_in_the_background_keeps_the_shown_one() {
    let tabs = with_named_tabs(&["one", "two", "three"]);

    let step = tabs.close_tab(tab_called(&tabs, "one"));

    assert_eq!(step.workspace.active_tab().unwrap().name, "three");
    assert!(step.panes_to_start.is_empty());
}

#[test]
fn requests_for_a_tab_that_is_gone_change_nothing() {
    let tabs = with_named_tabs(&["one", "two"]);
    let one = tab_called(&tabs, "one");

    assert_eq!(tabs.with_shown_tab(UNKNOWN), tabs);
    assert_eq!(tabs.with_renamed_tab(UNKNOWN, "three"), tabs);
    assert_eq!(tabs.with_tab_before(UNKNOWN, one), tabs);
    assert_eq!(tabs.with_tab_before(one, UNKNOWN), tabs);
    assert_eq!(tabs.with_nudged_tab(UNKNOWN, Step::Back), tabs);
    assert_eq!(tabs.with_tab_in_new_group(UNKNOWN), tabs);
    assert_eq!(tabs.close_tab(UNKNOWN).workspace, tabs);
    assert_eq!(tabs.duplicate_tab(UNKNOWN).workspace, tabs);
}
