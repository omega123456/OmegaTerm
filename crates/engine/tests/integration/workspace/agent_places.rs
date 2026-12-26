use omegaterm_engine::contract::agents::AgentId;
use omegaterm_engine::contract::background_agents::AgentPlace;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::{PaneAgent, SplitTree};
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::workspace::agent_places::{AgentPlacement, AgentToOpen, OpenedAgents};
use omegaterm_engine::workspace::areas::Area;
use omegaterm_engine::workspace::split_tree::Edge;
use omegaterm_engine::workspace::state::Workspace;
use omegaterm_engine::workspace::tab_room::TabRoom;

use super::support::{
    ROOMY, active_panes, active_splits, active_tab, existing_folder, focused, last_group,
    new_workspace, room, split,
};

const ROUNDING_ERROR: f64 = 1e-9;

pub fn agents(count: usize) -> Vec<AgentToOpen> {
    (1..=count)
        .map(|number| AgentToOpen {
            agent: PaneAgent {
                agent: AgentId("claude".into()),
                launcher: "claude".into(),
                conversation: None,
                login_folder: None,
                background_session: Some(format!("job-{number}")),
            },
            folder: existing_folder(),
        })
        .collect()
}

fn placed(starter: PaneId, place: AgentPlace) -> AgentPlacement {
    AgentPlacement {
        place,
        starter: Some(starter),
        room: ROOMY,
    }
}

fn two_panes() -> Workspace {
    let workspace = new_workspace();
    let starter = focused(&workspace);
    split(&workspace, starter, Edge::Right).with_focused_pane(starter)
}

fn opened(workspace: &Workspace, place: AgentPlace) -> OpenedAgents {
    workspace
        .open_agents(&agents(1), placed(focused(workspace), place))
        .unwrap()
}

fn assert_area(area: Area, expected: [f64; 4]) {
    let found = [area.left, area.top, area.width, area.height];
    let is_there = found
        .iter()
        .zip(expected)
        .all(|(found, expected)| (found - expected).abs() < ROUNDING_ERROR);
    assert!(is_there, "{found:?} instead of {expected:?}");
}

fn area_in(splits: &SplitTree, pane: PaneId) -> Area {
    splits.area_of(pane).unwrap()
}

#[test]
fn an_agent_opens_at_each_edge_of_the_tab_or_of_its_starter() {
    const THIRD: f64 = 1.0 / 3.0;
    let workspace = two_panes();
    let expected = [
        (AgentPlace::BottomOfTab, [0.0, 0.5, 1.0, 0.5]),
        (AgentPlace::TopOfTab, [0.0, 0.0, 1.0, 0.5]),
        (AgentPlace::RightOfTab, [2.0 * THIRD, 0.0, THIRD, 1.0]),
        (AgentPlace::LeftOfTab, [0.0, 0.0, THIRD, 1.0]),
        (AgentPlace::BelowStarter, [0.0, 0.5, 0.5, 0.5]),
        (AgentPlace::AboveStarter, [0.0, 0.0, 0.5, 0.5]),
        (AgentPlace::RightOfStarter, [0.25, 0.0, 0.25, 1.0]),
        (AgentPlace::LeftOfStarter, [0.0, 0.0, 0.25, 1.0]),
    ];

    for (place, area) in expected {
        let opened = opened(&workspace, place);
        let splits = active_splits(&opened.step.workspace);
        assert_eq!(splits.panes().len(), 3, "{place}");
        assert_area(area_in(&splits, opened.panes[0]), area);
    }
}

#[test]
fn a_whole_new_side_takes_an_equal_part_of_the_columns() {
    let workspace = two_panes();
    let equal_width = 1.0 / 3.0;

    let opened = opened(&workspace, AgentPlace::RightOfTab);

    for pane in active_splits(&opened.step.workspace).pane_areas() {
        assert!((pane.area.width - equal_width).abs() < ROUNDING_ERROR);
    }
}

#[test]
fn several_agents_share_the_new_area_and_leave_their_starter_wide() {
    let workspace = two_panes();
    let starter = focused(&workspace);

    let opened = workspace
        .open_agents(&agents(3), placed(starter, AgentPlace::RightOfTab))
        .unwrap();

    let splits = active_splits(&opened.step.workspace);
    let third = 1.0 / 3.0;
    for (pane, top) in opened.panes.iter().zip([0.0, third, 2.0 * third]) {
        assert_area(area_in(&splits, *pane), [2.0 * third, top, third, third]);
    }
}

#[test]
fn opened_agents_start_at_once_in_their_folder_and_leave_the_focus_alone() {
    let workspace = two_panes();
    let starter = focused(&workspace);

    let opened = opened(&workspace, AgentPlace::BelowStarter);

    let [launch] = opened.step.panes_to_start.as_slice() else {
        panic!("one pane must start");
    };
    assert_eq!(launch.pane, opened.panes[0]);
    assert_eq!(launch.shell, ShellId::Zsh);
    assert_eq!(launch.folder, existing_folder());
    assert_eq!(launch.resumed_agent, Some(agents(1)[0].agent.clone()));
    assert!(launch.is_agent_wanted_now);
    let next = opened.step.workspace;
    assert_eq!(focused(&next), starter);
    assert!(next.shows_background_agent(opened.panes[0]));
}

#[test]
fn closing_the_opened_panes_gives_the_old_arrangement_back() {
    let workspace = two_panes();
    let starter = focused(&workspace);
    for place in AgentPlace::ALL {
        let opened = workspace
            .open_agents(&agents(2), placed(starter, *place))
            .unwrap();

        let undone = opened.step.workspace.close_for_good(&opened.panes);

        assert_eq!(undone.workspace.layout(), workspace.layout(), "{place}");
        assert_eq!(undone.panes_to_stop, opened.panes);
    }
}

#[test]
fn a_place_is_refused_when_any_pane_would_become_too_small() {
    let workspace = two_panes();
    let starter = focused(&workspace);
    let narrow = |columns: f64, place: AgentPlace| {
        let placement = AgentPlacement {
            room: room(columns, 60.0),
            ..placed(starter, place)
        };
        workspace.open_agents(&agents(1), placement).is_some()
    };

    assert!(narrow(65.0, AgentPlace::RightOfTab));
    assert!(!narrow(55.0, AgentPlace::RightOfTab));
    assert!(!narrow(65.0, AgentPlace::RightOfStarter));
    assert!(narrow(55.0, AgentPlace::BottomOfTab));
}

#[test]
fn agents_open_together_in_one_tab_beside_the_tab_of_their_starter() {
    let grouped = {
        let workspace = new_workspace();
        workspace.with_tab_in_new_group(active_tab(&workspace))
    };
    let group = last_group(&grouped);
    let starter = focused(&grouped);
    let workspace = grouped
        .open_tab(&ShellId::Zsh, Some(group))
        .workspace
        .with_focused_pane(starter);

    let opened = workspace
        .open_agents(&agents(4), placed(starter, AgentPlace::NewTab))
        .unwrap();

    let next = opened.step.workspace;
    let tab = &next.layout().tabs[1];
    assert_eq!(next.layout().tabs.len(), 3);
    assert_eq!(tab.group, Some(group));
    assert_eq!(tab.splits.pane_ids(), opened.panes);
    assert_eq!(active_panes(&next), [starter]);
    let last = area_in(&tab.splits, opened.panes[3]);
    assert_area(last, [0.5, 0.5, 0.5, 0.5]);
}

#[test]
fn up_to_three_agents_stand_side_by_side_in_a_tab() {
    let workspace = new_workspace();
    let third = 1.0 / 3.0;

    let opened = workspace
        .open_agents(&agents(3), placed(focused(&workspace), AgentPlace::NewTab))
        .unwrap();

    let tab = opened
        .step
        .workspace
        .tab_holding(opened.panes[2])
        .unwrap()
        .clone();
    assert_area(
        area_in(&tab.splits, opened.panes[2]),
        [2.0 * third, 0.0, third, 1.0],
    );
}

#[test]
fn agents_that_do_not_fit_in_one_tab_get_another() {
    let workspace = new_workspace();
    let placement = AgentPlacement {
        room: room(50.0, 20.0),
        ..placed(focused(&workspace), AgentPlace::NewTab)
    };

    let opened = workspace.open_agents(&agents(5), placement).unwrap();

    let next = opened.step.workspace;
    let panes_in_tabs: Vec<PaneId> = next.layout().tabs[1..]
        .iter()
        .flat_map(|tab| tab.splits.pane_ids())
        .collect();
    assert!(next.layout().tabs.len() > 2);
    assert_eq!(panes_in_tabs, opened.panes);
}

#[test]
fn agents_whose_starter_is_gone_open_in_a_new_tab_only() {
    let workspace = new_workspace();
    let without_starter = |place: AgentPlace| {
        workspace.open_agents(
            &agents(1),
            AgentPlacement {
                starter: None,
                ..placed(PaneId::unique(), place)
            },
        )
    };

    assert!(without_starter(AgentPlace::BottomOfTab).is_none());
    assert!(without_starter(AgentPlace::NewTab).is_some());
    assert!(
        workspace
            .open_agents(&[], placed(focused(&workspace), AgentPlace::NewTab))
            .is_none()
    );
}

#[test]
fn a_preview_shows_what_opening_would_do() {
    let workspace = two_panes();
    let starter = focused(&workspace);
    let tiny: TabRoom = room(10.0, 5.0);

    for place in AgentPlace::ALL {
        let placement = placed(starter, *place);
        let opened = workspace.open_agents(&agents(2), placement).unwrap();
        let preview = workspace.preview_of_agents(2, placement).unwrap();
        let next = opened.step.workspace;
        let tab = next.tab_holding(opened.panes[0]).unwrap();
        for (shown, real) in preview.added.iter().zip(&opened.panes) {
            assert_eq!(preview.splits.area_of(*shown), tab.splits.area_of(*real));
        }
    }
    let no_room = AgentPlacement {
        room: tiny,
        ..placed(starter, AgentPlace::BelowStarter)
    };
    assert_eq!(workspace.preview_of_agents(1, no_room), None);
}
