use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::identifiers::{GroupId, TabId};
use omegaterm_engine::workspace::split_tree::Edge;
use omegaterm_engine::workspace::urgency::UrgentPane;

use super::support::{
    active_tab, focused, last_group, new_workspace, split, tab_called, with_named_tabs,
};

#[test]
fn a_tab_shows_the_first_of_its_most_urgent_panes() {
    let workspace = new_workspace();
    let left = focused(&workspace);
    let workspace = split(&workspace, left, Edge::Right);
    let middle = focused(&workspace);
    let workspace = split(&workspace, middle, Edge::Right);

    let urgent = workspace.most_urgent_in_tab(active_tab(&workspace), |pane| {
        if pane == left {
            return Some(AgentStatus::Idle);
        }
        Some(AgentStatus::Failed)
    });

    assert_eq!(
        urgent,
        Some(UrgentPane {
            pane: middle,
            status: AgentStatus::Failed
        })
    );
}

#[test]
fn a_group_shows_the_most_urgent_status_of_all_its_tabs() {
    let tabs = with_named_tabs(&["one", "two", "outside"]);
    let one = tab_called(&tabs, "one");
    let two = tab_called(&tabs, "two");
    let grouped = tabs.with_tab_in_new_group(one);
    let group = last_group(&grouped);
    let grouped = grouped.with_tab_in_group(two, Some(group));
    let waiting = grouped.tab(two).unwrap().focused_pane;
    let outside = focused(&grouped);

    let urgent = grouped.most_urgent_in_group(group, |pane| {
        let is_waiting = pane == waiting || pane == outside;
        is_waiting.then_some(AgentStatus::NeedsYou)
    });

    assert_eq!(urgent.unwrap().pane, waiting);
}

#[test]
fn nothing_is_urgent_without_agents() {
    let workspace = new_workspace();

    assert_eq!(
        workspace.most_urgent_in_tab(active_tab(&workspace), |_| None),
        None
    );
    assert_eq!(
        workspace.most_urgent_in_tab(TabId::from_number(0), |_| Some(AgentStatus::Done)),
        None
    );
    assert_eq!(
        workspace.most_urgent_in_group(GroupId::from_number(0), |_| Some(AgentStatus::Done)),
        None
    );
}
