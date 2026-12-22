use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourChanges};
use omegaterm_engine::contract::identifiers::GroupId;
use omegaterm_engine::contract::layout::{ColourOwner, GROUP_COLOURS, OwnColours};
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::workspace::state::Workspace;
use omegaterm_engine::workspace::tabs::Step;

use super::support::{
    active_tab, focused, last_group, new_workspace, tab_called, tab_names, with_named_tabs,
};

const UNKNOWN: GroupId = GroupId::from_number(u64::MAX);

fn group_names(workspace: &Workspace) -> Vec<&str> {
    workspace
        .layout()
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect()
}

fn with_named_groups(names: &[&str]) -> Workspace {
    names.iter().fold(new_workspace(), |workspace, name| {
        let added = workspace.with_new_group();
        added.with_renamed_group(last_group(&added), name)
    })
}

fn red(hex: u32) -> ColourChanges {
    ColourChanges::from([(ColourRole::Red, Colour::from_hex(hex))])
}

#[test]
fn new_groups_take_the_first_free_colour() {
    let groups = (0..7).fold(new_workspace(), |workspace, _| workspace.with_new_group());
    let colours: Vec<Colour> = groups
        .layout()
        .groups
        .iter()
        .map(|group| group.colour)
        .collect();

    assert_eq!(colours[..6], GROUP_COLOURS);
    assert_eq!(colours[6], GROUP_COLOURS[0]);
    assert_eq!(group_names(&groups)[0], "New group");
}

#[test]
fn a_group_can_be_recoloured_and_renamed() {
    let workspace = with_named_groups(&["Servers"]);
    let group = last_group(&workspace);

    let changed = workspace
        .with_group_colour(group, GROUP_COLOURS[4])
        .with_renamed_group(group, " ");

    assert_eq!(changed.group(group).unwrap().colour, GROUP_COLOURS[4]);
    assert_eq!(group_names(&changed), ["Servers"]);
}

#[test]
fn showing_or_moving_a_tab_into_a_folded_group_unfolds_it() {
    let tabs = with_named_tabs(&["one", "two"]);
    let one = tab_called(&tabs, "one");
    let two = tab_called(&tabs, "two");
    let grouped = tabs.with_tab_in_new_group(one);
    let group = last_group(&grouped);
    let folded = grouped.with_group_folded(group, true);
    assert!(folded.group(group).unwrap().is_folded);

    let pane_in_group = folded.tab(one).unwrap().focused_pane;
    assert!(!folded.with_shown_tab(one).group(group).unwrap().is_folded);
    assert!(
        !folded
            .with_focused_pane(pane_in_group)
            .group(group)
            .unwrap()
            .is_folded
    );
    let moved = folded.with_tab_in_group(two, Some(group));
    assert!(!moved.group(group).unwrap().is_folded);
}

#[test]
fn removing_a_group_keeps_its_tabs() {
    let tabs = with_named_tabs(&["one", "two"]);
    let grouped = tabs.with_tab_in_new_group(tab_called(&tabs, "two"));

    let ungrouped = grouped.without_group(last_group(&grouped));

    assert!(ungrouped.layout().groups.is_empty());
    assert_eq!(tab_names(&ungrouped), ["one", "two"]);
    let taken_out = grouped.with_tab_in_group(tab_called(&grouped, "two"), None);
    assert_eq!(taken_out.active_group(), None);
}

#[test]
fn groups_can_be_put_in_another_order() {
    let workspace = with_named_groups(&["one", "two", "three"]);
    let [one, two, three] = [0, 1, 2].map(|position| workspace.layout().groups[position].id);

    let dragged = workspace.with_group_before(three, one);
    assert_eq!(group_names(&dragged), ["three", "one", "two"]);
    assert_eq!(dragged.with_group_before(one, one), dragged);

    let nudged = workspace.with_nudged_group(two, Step::Back);
    assert_eq!(group_names(&nudged), ["two", "one", "three"]);
    assert_eq!(nudged.with_nudged_group(two, Step::Back), nudged);
    assert_eq!(workspace.with_nudged_group(three, Step::Forward), workspace);
}

#[test]
fn a_duplicated_group_has_copies_of_its_tabs() {
    let tabs = with_named_tabs(&["one", "two"]);
    let grouped = tabs.with_tab_in_new_group(tab_called(&tabs, "one"));
    let group = last_group(&grouped);
    let other = grouped.with_new_group();

    let step = other.duplicate_group(group);

    assert_eq!(
        group_names(&step.workspace),
        ["New group", "New group copy", "New group"]
    );
    assert_eq!(tab_names(&step.workspace), ["one", "one", "two"]);
    assert_eq!(step.panes_to_start.len(), 1);
    assert_eq!(
        step.workspace.layout().active_tab,
        other.layout().active_tab
    );
}

#[test]
fn own_colours_of_a_tab_come_after_those_of_its_group() {
    let workspace = new_workspace();
    let tab = active_tab(&workspace);
    let grouped = workspace.with_tab_in_new_group(tab);
    let group = last_group(&grouped);
    let own = |owner, hex| OwnColours {
        owner,
        colours: red(hex),
    };

    let coloured = grouped
        .with_own_colours(own(ColourOwner::Tab(tab), 0x000002))
        .with_own_colours(own(ColourOwner::Group(group), 0x000001));

    assert_eq!(
        coloured.colour_changes_from_group_to_tab(tab),
        [&red(0x000001), &red(0x000002)]
    );
    assert_eq!(
        coloured.own_colours(ColourOwner::Group(group)),
        Some(own(ColourOwner::Group(group), 0x000001))
    );
    assert_eq!(
        coloured.own_colours(ColourOwner::Tab(tab)),
        Some(own(ColourOwner::Tab(tab), 0x000002))
    );
    assert_eq!(coloured.own_colours(ColourOwner::Group(UNKNOWN)), None);
}

#[test]
fn requests_for_a_group_that_is_gone_change_nothing() {
    let workspace = with_named_groups(&["one"]);
    let one = last_group(&workspace);
    let tab = active_tab(&workspace);

    assert_eq!(workspace.with_group_before(UNKNOWN, one), workspace);
    assert_eq!(workspace.with_group_before(one, UNKNOWN), workspace);
    assert_eq!(workspace.with_nudged_group(UNKNOWN, Step::Back), workspace);
    assert_eq!(workspace.with_tab_in_group(tab, Some(UNKNOWN)), workspace);
    assert_eq!(workspace.duplicate_group(UNKNOWN).workspace, workspace);
    let opened = workspace.open_tab(&ShellId::Zsh, Some(UNKNOWN)).workspace;
    assert_eq!(opened.active_group(), None);
    assert_ne!(focused(&opened), focused(&workspace));
}
