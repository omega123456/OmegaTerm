use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::SplitTree;
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::workspace::panes::PanePlacement;
use omegaterm_engine::workspace::split_tree::{Edge, MOST_NESTED_SPLITS, Neighbour};
use omegaterm_engine::workspace::state::Workspace;
use omegaterm_engine::workspace::tab_room::{CellSpan, TabRoom};

use super::support::{
    ROOMY, active_panes, active_splits, active_tab, beside, existing_folder, focused, home,
    new_workspace, room, split,
};

const UNKNOWN: PaneId = PaneId::from_number(u64::MAX);

struct ThreePanes {
    workspace: Workspace,
    left: PaneId,
    top_right: PaneId,
    bottom_right: PaneId,
}

fn three_panes() -> ThreePanes {
    let first = new_workspace();
    let left = focused(&first);
    let two = split(&first, left, Edge::Right);
    let top_right = focused(&two);
    let workspace = split(&two, top_right, Edge::Bottom);
    let bottom_right = focused(&workspace);
    ThreePanes {
        workspace,
        left,
        top_right,
        bottom_right,
    }
}

fn placed(pane: PaneId, edge: Edge, room: TabRoom) -> PanePlacement {
    PanePlacement {
        neighbour: Neighbour { pane, edge },
        room,
    }
}

#[test]
fn a_split_opens_the_default_shell_in_the_same_folder() {
    let first = new_workspace().open_tab(&ShellId::Fish, None).workspace;
    let original = focused(&first);
    let in_folder = first.with_pane_folder(original, existing_folder());

    let step = in_folder.split_pane(beside(original, Edge::Right)).unwrap();

    let launch = &step.panes_to_start[0];
    assert_eq!(launch.shell, ShellId::Zsh);
    assert_eq!(launch.folder, existing_folder());
    assert_eq!(launch.first_command, None);
    assert_eq!(focused(&step.workspace), launch.pane);
    assert!(step.panes_to_stop.is_empty());
}

#[test]
fn a_duplicate_keeps_the_shell_and_the_folder() {
    let first = new_workspace().open_tab(&ShellId::Fish, None).workspace;
    let original = focused(&first);
    let in_folder = first.with_pane_folder(original, existing_folder());

    let step = in_folder.duplicate_pane(original, ROOMY).unwrap();

    let launch = &step.panes_to_start[0];
    assert_eq!(launch.shell, ShellId::Fish);
    assert_eq!(launch.folder, existing_folder());
    assert_eq!(active_panes(&step.workspace), [original, launch.pane]);
}

#[test]
fn a_changed_default_shell_is_used_for_the_next_split() {
    let workspace = new_workspace().with_default_shell(ShellId::Bash);

    let step = workspace
        .split_pane(beside(focused(&workspace), Edge::Right))
        .unwrap();

    assert_eq!(*workspace.default_shell(), ShellId::Bash);
    assert_eq!(step.panes_to_start[0].shell, ShellId::Bash);
}

#[test]
fn a_folder_that_is_gone_is_replaced_by_the_home_folder() {
    let workspace = new_workspace();
    let original = focused(&workspace);
    let in_lost_folder = workspace.with_pane_folder(original, "no/such/folder".into());

    let step = in_lost_folder
        .split_pane(beside(original, Edge::Right))
        .unwrap();

    assert_eq!(step.panes_to_start[0].folder, home());
}

#[test]
fn a_folder_inside_wsl_is_left_for_wsl_to_check() {
    let shell = ShellId::Wsl("Ubuntu".into());
    let workspace = new_workspace().open_tab(&shell, None).workspace;
    let original = focused(&workspace);
    let in_linux_folder = workspace.with_pane_folder(original, "/home/me/code".into());

    let step = in_linux_folder.duplicate_pane(original, ROOMY).unwrap();

    assert_eq!(
        step.panes_to_start[0].folder.to_str(),
        Some("/home/me/code")
    );
}

#[test]
fn each_edge_puts_the_new_pane_on_its_side() {
    let workspace = new_workspace();
    let original = focused(&workspace);

    for edge in Edge::ALL {
        let after = split(&workspace, original, edge);
        let is_new_pane_first = active_panes(&after)[1] == original;
        assert_eq!(is_new_pane_first, matches!(edge, Edge::Left | Edge::Top));
        let SplitTree::Split(split) = active_splits(&after) else {
            panic!("nothing was split");
        };
        assert_eq!(split.direction, edge.direction());
    }
}

#[test]
fn a_split_is_refused_when_a_half_would_be_too_small() {
    let workspace = new_workspace();
    let pane = focused(&workspace);
    let is_allowed = |edge, room| workspace.split_pane(placed(pane, edge, room)).is_some();

    assert!(is_allowed(Edge::Right, room(40.0, 5.0)));
    assert!(!is_allowed(Edge::Right, room(39.0, 5.0)));
    assert!(is_allowed(Edge::Bottom, room(20.0, 10.0)));
    assert!(!is_allowed(Edge::Bottom, room(20.0, 9.0)));
    assert!(!is_allowed(Edge::Bottom, room(19.0, 10.0)));
}

#[test]
fn headers_and_padding_count_when_a_split_is_checked() {
    let workspace = new_workspace();
    let pane = focused(&workspace);
    let with_frames = TabRoom {
        whole_tab: CellSpan {
            columns: 43.0,
            rows: 24.0,
        },
        lost_in_each_pane: CellSpan {
            columns: 2.0,
            rows: 1.5,
        },
    };

    assert!(
        workspace
            .split_pane(placed(pane, Edge::Right, with_frames))
            .is_none()
    );
    assert!(
        workspace
            .split_pane(placed(pane, Edge::Bottom, with_frames))
            .is_some()
    );
}

#[test]
fn a_duplicate_needs_as_much_room_as_a_split() {
    let workspace = new_workspace();

    assert!(
        workspace
            .duplicate_pane(focused(&workspace), room(30.0, 30.0))
            .is_none()
    );
}

#[test]
fn splits_are_never_nested_more_deeply_than_the_layout_file_can_hold() {
    let mut workspace = new_workspace();
    for _ in 0..MOST_NESTED_SPLITS {
        let equal = workspace.with_equal_panes(active_tab(&workspace));
        workspace = split(&equal, focused(&equal), Edge::Right);
    }

    let one_too_many = beside(focused(&workspace), Edge::Right);

    assert_eq!(workspace.split_pane(one_too_many), None);
}

#[test]
fn a_pane_can_be_dragged_beside_another() {
    let panes = three_panes();

    let moved = panes
        .workspace
        .with_pane_moved(panes.bottom_right, beside(panes.left, Edge::Top))
        .unwrap();

    assert_eq!(
        active_panes(&moved),
        [panes.bottom_right, panes.left, panes.top_right]
    );
    assert_eq!(focused(&moved), panes.bottom_right);
}

#[test]
fn two_small_panes_can_still_change_places() {
    let first = new_workspace();
    let left = focused(&first);
    let workspace = split(&first, left, Edge::Right);
    let right = focused(&workspace);

    let swapped = workspace
        .with_pane_moved(right, placed(left, Edge::Left, room(30.0, 6.0)))
        .unwrap();
    let stacked = workspace.with_pane_moved(right, placed(left, Edge::Top, room(30.0, 6.0)));

    assert_eq!(active_panes(&swapped), [right, left]);
    assert_eq!(stacked, None);
}

#[test]
fn moving_the_last_pane_of_a_tab_removes_the_tab() {
    let first = new_workspace();
    let target = focused(&first);
    let opened = first.open_tab(&ShellId::Bash, None).workspace;
    let moved_pane = focused(&opened);

    let moved = opened
        .with_pane_moved(moved_pane, beside(target, Edge::Bottom))
        .unwrap();

    assert_eq!(moved.layout().tabs.len(), 1);
    assert_eq!(active_panes(&moved), [target, moved_pane]);
}

#[test]
fn a_pane_is_not_moved_beside_itself_or_beside_nothing() {
    let panes = three_panes();
    let workspace = &panes.workspace;

    assert_eq!(
        workspace.with_pane_moved(panes.left, beside(panes.left, Edge::Top)),
        None
    );
    assert_eq!(
        workspace.with_pane_moved(panes.left, beside(UNKNOWN, Edge::Top)),
        None
    );
    assert_eq!(
        workspace.with_pane_moved(UNKNOWN, beside(panes.left, Edge::Top)),
        None
    );
}

#[test]
fn a_pane_can_move_to_its_own_tab_in_the_same_group() {
    let panes = three_panes();
    let grouped = panes
        .workspace
        .with_tab_in_new_group(active_tab(&panes.workspace));

    let moved = grouped.with_pane_in_own_tab(panes.top_right, "vim");

    let own_tab = moved.active_tab().unwrap();
    assert_eq!(own_tab.name, "vim");
    assert_eq!(own_tab.group, grouped.active_group());
    assert_eq!(active_panes(&moved), [panes.top_right]);
    assert_eq!(moved.with_pane_in_own_tab(panes.top_right, "again"), moved);
}

#[test]
fn focus_moves_to_the_pane_that_touches_the_middle() {
    let panes = three_panes();
    let at_left = panes.workspace.with_focused_pane(panes.left);
    let uneven = at_left.with_divider_moved(panes.bottom_right, Edge::Bottom);

    assert_eq!(
        focused(&uneven.with_focus_moved(Edge::Right)),
        panes.top_right
    );
    let uneven = uneven
        .with_divider_moved(panes.bottom_right, Edge::Top)
        .with_divider_moved(panes.bottom_right, Edge::Top);
    let at_right = uneven.with_focus_moved(Edge::Right);
    assert_eq!(focused(&at_right), panes.bottom_right);
    assert_eq!(
        focused(&at_right.with_focus_moved(Edge::Top)),
        panes.top_right
    );
    assert_eq!(focused(&at_right.with_focus_moved(Edge::Left)), panes.left);
    assert_eq!(at_right.with_focus_moved(Edge::Bottom), at_right);
    let at_top = at_right.with_focus_moved(Edge::Top);
    assert_eq!(
        focused(&at_top.with_focus_moved(Edge::Bottom)),
        panes.bottom_right
    );
}

#[test]
fn a_zoomed_pane_is_the_only_visible_one_until_another_gets_the_focus() {
    let panes = three_panes();

    let zoomed = panes.workspace.with_zoom_switched(panes.left);
    assert_eq!(zoomed.visible_panes(), [panes.left]);
    assert_eq!(focused(&zoomed), panes.left);

    assert_eq!(
        zoomed.with_zoom_switched(panes.left).visible_panes().len(),
        3
    );
    assert_eq!(
        zoomed.with_focused_pane(panes.left).visible_panes().len(),
        1
    );
    assert_eq!(
        zoomed
            .with_focused_pane(panes.top_right)
            .visible_panes()
            .len(),
        3
    );
}

#[test]
fn a_single_pane_cannot_be_zoomed() {
    let workspace = new_workspace();

    assert_eq!(workspace.with_zoom_switched(focused(&workspace)), workspace);
}

#[test]
fn requests_for_a_pane_that_is_gone_change_nothing() {
    let workspace = three_panes().workspace;

    assert_eq!(workspace.split_pane(beside(UNKNOWN, Edge::Right)), None);
    assert_eq!(workspace.duplicate_pane(UNKNOWN, ROOMY), None);
    assert_eq!(workspace.close_pane(UNKNOWN).workspace, workspace);
    assert_eq!(workspace.with_focused_pane(UNKNOWN), workspace);
    assert_eq!(workspace.with_zoom_switched(UNKNOWN), workspace);
    assert_eq!(workspace.with_divider_moved(UNKNOWN, Edge::Left), workspace);
    assert_eq!(workspace.with_pane_in_own_tab(UNKNOWN, "own"), workspace);
    assert_eq!(workspace.with_pane_folder(UNKNOWN, home()), workspace);
}
