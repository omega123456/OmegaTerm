use omegaterm_engine::contract::layout::{SplitDirection, SplitTree};
use omegaterm_engine::workspace::panes::Divider;
use omegaterm_engine::workspace::split_tree::{Edge, Side};
use omegaterm_engine::workspace::state::Workspace;

use super::support::{active_panes, active_splits, active_tab, focused, new_workspace, split};

const ROUNDING_ERROR: f64 = 1e-9;

fn share_of_first(workspace: &Workspace) -> f64 {
    match active_splits(workspace) {
        SplitTree::Pane(_) => 1.0,
        SplitTree::Split(split) => split.first_share,
    }
}

fn assert_share(workspace: &Workspace, expected: f64) {
    let share = share_of_first(workspace);
    assert!((share - expected).abs() < ROUNDING_ERROR, "{share}");
}

fn dragged_to(workspace: &Workspace, share: f64) -> Workspace {
    let divider = Divider {
        tab: active_tab(workspace),
        path: Vec::new(),
    };
    workspace.with_divider_at(&divider, share)
}

fn row_of(count: usize) -> Workspace {
    (1..count).fold(new_workspace(), |workspace, _| {
        let equal = workspace.with_equal_panes(active_tab(&workspace));
        split(&equal, focused(&equal), Edge::Right)
    })
}

#[test]
fn a_split_starts_in_the_middle_and_can_be_dragged_within_limits() {
    let workspace = row_of(2);

    assert_share(&workspace, 0.5);
    assert_share(&dragged_to(&workspace, 0.7), 0.7);
    assert_share(&dragged_to(&workspace, 0.01), 0.12);
    assert_share(&dragged_to(&workspace, 5.0), 0.88);
    assert_share(&dragged_to(&workspace, f64::NAN), 0.5);
}

#[test]
fn keys_move_the_nearest_divider_in_their_direction() {
    let left_and_right = row_of(2);
    let right = focused(&left_and_right);
    let workspace = split(&left_and_right, right, Edge::Bottom);
    let below = focused(&workspace);

    assert_share(&workspace.with_divider_moved(below, Edge::Left), 0.46);
    assert_share(&workspace.with_divider_moved(below, Edge::Right), 0.54);

    let moved_down = workspace.with_divider_moved(below, Edge::Bottom);
    assert_share(&moved_down, 0.5);
    let SplitTree::Split(outer) = active_splits(&moved_down) else {
        panic!("the panes are no longer split");
    };
    let SplitTree::Split(inner) = outer.second else {
        panic!("the right side is no longer split");
    };
    assert_eq!(inner.direction, SplitDirection::Stacked);
    assert!((inner.first_share - 0.54).abs() < ROUNDING_ERROR);
}

#[test]
fn a_nested_divider_is_found_by_its_path() {
    let left_and_right = row_of(2);
    let workspace = split(&left_and_right, focused(&left_and_right), Edge::Bottom);
    let divider = Divider {
        tab: active_tab(&workspace),
        path: vec![Side::Second],
    };

    let dragged = workspace.with_divider_at(&divider, 0.25);

    assert_share(&dragged, 0.5);
    let below = dragged.focused_pane().unwrap().id;
    let area = active_splits(&dragged).area_of(below).unwrap();
    assert!((area.height - 0.75).abs() < ROUNDING_ERROR);
}

#[test]
fn a_path_that_leads_nowhere_changes_nothing() {
    let workspace = row_of(2);
    let divider = Divider {
        tab: active_tab(&workspace),
        path: vec![Side::First, Side::First],
    };

    assert_eq!(workspace.with_divider_at(&divider, 0.3), workspace);
}

#[test]
fn a_single_pane_has_no_divider_to_move() {
    let workspace = new_workspace();

    assert_eq!(
        workspace.with_divider_moved(focused(&workspace), Edge::Left),
        workspace
    );
}

#[test]
fn equal_panes_are_equal_however_many_there_are() {
    for count in [2, 3, 8, 9, 25] {
        let workspace = row_of(count);
        let equal = workspace.with_equal_panes(active_tab(&workspace));
        let equal_width = 1.0 / f64::from(u32::try_from(count).unwrap());

        for pane in active_splits(&equal).pane_areas() {
            assert!((pane.area.width - equal_width).abs() < ROUNDING_ERROR);
        }
        assert_eq!(active_panes(&equal), active_panes(&workspace));
    }
}

#[test]
fn a_small_share_grows_back_when_its_reason_is_gone() {
    let many = row_of(12);
    let equal = many.with_equal_panes(active_tab(&many));
    let closed = active_panes(&equal)
        .into_iter()
        .skip(2)
        .fold(equal, |workspace, pane| {
            workspace.close_pane(pane).workspace
        });

    assert_eq!(active_panes(&closed).len(), 2);
    assert_share(&closed, 0.12);
}
