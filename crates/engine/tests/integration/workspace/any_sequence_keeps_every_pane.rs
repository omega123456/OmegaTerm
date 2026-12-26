use std::collections::BTreeSet;

use omegaterm_engine::contract::background_agents::AgentPlace;
use omegaterm_engine::contract::identifiers::{GroupId, PaneId, TabId};
use omegaterm_engine::contract::layout::{Split, SplitTree, Tab};
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::workspace::agent_places::AgentPlacement;
use omegaterm_engine::workspace::panes::{Divider, PanePlacement};
use omegaterm_engine::workspace::split_tree::{Edge, Neighbour, SMALLEST_SHARE, Side};
use omegaterm_engine::workspace::state::{Workspace, WorkspaceStep};
use omegaterm_engine::workspace::tab_room::TabRoom;
use omegaterm_engine::workspace::tabs::Step;
use proptest::prelude::{Just, ProptestConfig, Strategy, any, prop_oneof, proptest};
use proptest::sample::{Index, select};

use super::agent_places::agents;
use super::support::{ROOMY, active_tab, new_panes, new_workspace, room};

const ROUNDING_ERROR: f64 = 1e-9;
const NARROW: TabRoom = room(130.0, 40.0);

#[derive(Clone, Debug)]
enum Action {
    Split(Index, Edge),
    OpenAgents(Index, AgentPlace, usize),
    MovePane(Index, Index, Edge),
    MoveToOwnTab(Index),
    ClosePane(Index),
    Zoom(Index),
    MoveDivider(Index, Edge),
    DragDivider(Vec<Side>, f64),
    MakeEqual,
    Focus(Edge),
    ChangeFolder(Index),
    OpenTab,
    DuplicateTab(Index),
    CloseTab(Index),
    MoveTab(Index, Index),
    NudgeTab(Index, Step),
    ShowNeighbourTab(Step),
    Reopen,
    NewGroup(Index),
    RemoveGroup(Index),
    DuplicateGroup(Index),
    NudgeGroup(Index, Step),
    Restart,
}

fn any_edge() -> impl Strategy<Value = Edge> {
    select(&Edge::ALL[..])
}

fn any_step() -> impl Strategy<Value = Step> {
    select(&[Step::Back, Step::Forward][..])
}

fn any_path() -> impl Strategy<Value = Vec<Side>> {
    proptest::collection::vec(select(&[Side::First, Side::Second][..]), 0..4)
}

fn pane_action() -> impl Strategy<Value = Action> {
    let index = any::<Index>;
    prop_oneof![
        6 => (index(), any_edge()).prop_map(|(pane, edge)| Action::Split(pane, edge)),
        3 => (index(), select(AgentPlace::ALL), 1_usize..7)
            .prop_map(|(starter, place, count)| Action::OpenAgents(starter, place, count)),
        3 => (index(), index(), any_edge())
            .prop_map(|(moved, target, edge)| Action::MovePane(moved, target, edge)),
        1 => index().prop_map(Action::MoveToOwnTab),
        3 => index().prop_map(Action::ClosePane),
        1 => index().prop_map(Action::Zoom),
        2 => (index(), any_edge()).prop_map(|(pane, edge)| Action::MoveDivider(pane, edge)),
        2 => (any_path(), -1.0..2.0).prop_map(|(path, share)| Action::DragDivider(path, share)),
        1 => Just(Action::MakeEqual),
        1 => any_edge().prop_map(Action::Focus),
        1 => index().prop_map(Action::ChangeFolder),
    ]
}

fn tab_action() -> impl Strategy<Value = Action> {
    let index = any::<Index>;
    prop_oneof![
        2 => Just(Action::OpenTab),
        1 => index().prop_map(Action::DuplicateTab),
        2 => index().prop_map(Action::CloseTab),
        1 => (index(), index()).prop_map(|(moved, target)| Action::MoveTab(moved, target)),
        1 => (index(), any_step()).prop_map(|(tab, step)| Action::NudgeTab(tab, step)),
        1 => any_step().prop_map(Action::ShowNeighbourTab),
        6 => Just(Action::Reopen),
        1 => index().prop_map(Action::NewGroup),
        1 => index().prop_map(Action::RemoveGroup),
        1 => index().prop_map(Action::DuplicateGroup),
        1 => (index(), any_step()).prop_map(|(group, step)| Action::NudgeGroup(group, step)),
        1 => Just(Action::Restart),
    ]
}

fn any_actions() -> impl Strategy<Value = Vec<Action>> {
    proptest::collection::vec(prop_oneof![2 => pane_action(), 1 => tab_action()], 1..40)
}

struct Window {
    workspace: Workspace,
    running: BTreeSet<PaneId>,
    room: TabRoom,
}

impl Window {
    fn new(room: TabRoom) -> Self {
        let workspace = new_workspace();
        let running = workspace.all_panes().into_iter().collect();
        Self {
            workspace,
            running,
            room,
        }
    }

    fn pane(&self, index: &Index) -> PaneId {
        *index.get(&self.workspace.all_panes())
    }

    fn tab(&self, index: &Index) -> TabId {
        index.get(&self.workspace.layout().tabs).id
    }

    fn group(&self, index: &Index) -> GroupId {
        let groups = &self.workspace.layout().groups;
        if groups.is_empty() {
            return GroupId::from_number(0);
        }
        index.get(groups).id
    }

    fn placement(&self, index: &Index, edge: Edge) -> PanePlacement {
        PanePlacement {
            neighbour: Neighbour {
                pane: self.pane(index),
                edge,
            },
            room: self.room,
        }
    }

    fn perform(&mut self, action: &Action) {
        let workspace = &self.workspace;
        let step = match action {
            Action::Split(pane, edge) => self.after_split(self.placement(pane, *edge)),
            Action::OpenAgents(starter, place, count) => {
                self.after_opening_agents(*count, self.agent_placement(starter, *place))
            }
            Action::MovePane(moved, target, edge) => workspace
                .with_pane_moved(self.pane(moved), self.placement(target, *edge))
                .unwrap_or_else(|| workspace.clone())
                .into(),
            Action::MoveToOwnTab(pane) => workspace.with_pane_in_own_tab(self.pane(pane)).into(),
            Action::ClosePane(pane) => workspace.close_pane(self.pane(pane)),
            Action::Zoom(pane) => workspace.with_zoom_switched(self.pane(pane)).into(),
            Action::MoveDivider(pane, edge) => {
                workspace.with_divider_moved(self.pane(pane), *edge).into()
            }
            Action::DragDivider(path, share) => self.dragged(path, *share).into(),
            Action::MakeEqual => workspace.with_equal_panes(active_tab(workspace)).into(),
            Action::Focus(edge) => workspace.with_focus_moved(*edge).into(),
            Action::ChangeFolder(pane) => workspace
                .with_pane_folder(self.pane(pane), "elsewhere".into())
                .into(),
            _ => self.after_tab_action(action),
        };
        self.follow(step);
    }

    fn after_tab_action(&self, action: &Action) -> WorkspaceStep {
        let workspace = &self.workspace;
        match action {
            Action::OpenTab => workspace.open_tab(&ShellId::Bash, workspace.active_group()),
            Action::DuplicateTab(tab) => workspace.duplicate_tab(self.tab(tab)),
            Action::CloseTab(tab) => workspace.close_tab(self.tab(tab)),
            Action::MoveTab(moved, target) => workspace
                .with_tab_before(self.tab(moved), self.tab(target))
                .into(),
            Action::NudgeTab(tab, step) => workspace.with_nudged_tab(self.tab(tab), *step).into(),
            Action::ShowNeighbourTab(step) => workspace.with_neighbour_tab_shown(*step).into(),
            Action::NewGroup(tab) => workspace.with_tab_in_new_group(self.tab(tab)).into(),
            Action::RemoveGroup(group) => workspace.without_group(self.group(group)).into(),
            Action::DuplicateGroup(group) => workspace.duplicate_group(self.group(group)),
            Action::NudgeGroup(group, step) => {
                workspace.with_nudged_group(self.group(group), *step).into()
            }
            Action::Restart => self.restarted(),
            _ => workspace.reopen_closed(),
        }
    }

    fn after_split(&self, placement: PanePlacement) -> WorkspaceStep {
        let Some(step) = self.workspace.split_pane(placement) else {
            return self.workspace.clone().into();
        };
        let source = self.workspace.pane(placement.neighbour.pane).unwrap();
        let launch = &step.panes_to_start[0];
        assert_eq!(launch.shell, source.shell);
        let started = launch.pane;
        let splits = &step.workspace.tab_holding(started).unwrap().splits;
        let area = splits.area_of(started).unwrap();
        let columns = area.width * self.room.whole_tab.columns + ROUNDING_ERROR;
        let rows = area.height * self.room.whole_tab.rows + ROUNDING_ERROR;
        assert!(columns >= f64::from(PaneSize::SMALLEST.columns));
        assert!(rows >= f64::from(PaneSize::SMALLEST.rows));
        step
    }

    fn agent_placement(&self, starter: &Index, place: AgentPlace) -> AgentPlacement {
        AgentPlacement {
            place,
            starter: Some(self.pane(starter)),
            room: self.room,
        }
    }

    fn after_opening_agents(&self, count: usize, placement: AgentPlacement) -> WorkspaceStep {
        let opened = self.workspace.open_agents(&agents(count), placement);
        opened.map_or_else(
            || self.workspace.clone().into(),
            |opened| {
                assert_eq!(opened.panes.len(), count);
                opened.step
            },
        )
    }

    fn dragged(&self, path: &[Side], share: f64) -> Workspace {
        let divider = Divider {
            tab: active_tab(&self.workspace),
            path: path.into(),
        };
        self.workspace.with_divider_at(&divider, share)
    }

    fn restarted(&self) -> WorkspaceStep {
        let restored = Workspace::restore(self.workspace.layout(), new_panes());
        WorkspaceStep {
            panes_to_stop: self.workspace.all_panes(),
            ..restored
        }
    }

    fn follow(&mut self, step: WorkspaceStep) {
        for launch in &step.panes_to_start {
            assert!(self.running.insert(launch.pane), "started twice");
        }
        for pane in &step.panes_to_stop {
            assert!(self.running.remove(pane), "stopped without running");
        }
        self.workspace = step.workspace;
    }

    fn check(&self) {
        let shown = self.workspace.all_panes();
        let distinct: BTreeSet<PaneId> = shown.iter().copied().collect();
        assert_eq!(shown.len(), distinct.len(), "a pane is shown twice");
        assert_eq!(distinct, self.running);
        assert!(self.workspace.active_tab().is_some());
        for tab in &self.workspace.layout().tabs {
            self.check_tab(tab);
        }
    }

    fn check_tab(&self, tab: &Tab) {
        let has_no_or_known_group = tab
            .group
            .is_none_or(|group| self.workspace.group(group).is_some());
        assert!(has_no_or_known_group);
        assert!(tab.splits.contains(tab.focused_pane));
        assert!(
            tab.zoomed_pane
                .is_none_or(|zoomed| tab.splits.contains(zoomed))
        );
        check_shares(&tab.splits);
    }
}

fn check_shares(splits: &SplitTree) {
    let SplitTree::Split(split) = splits else {
        return;
    };
    let share = split.first_share;
    assert!(share + ROUNDING_ERROR >= smallest_share(split, Side::First));
    assert!(1.0 - share + ROUNDING_ERROR >= smallest_share(split, Side::Second));
    check_shares(&split.first);
    check_shares(&split.second);
}

fn smallest_share(split: &Split, side: Side) -> f64 {
    let count_in = |side| f64::from(u32::try_from(split.side(side).panes().len()).unwrap());
    let equal_share = count_in(side) / (count_in(Side::First) + count_in(Side::Second));
    SMALLEST_SHARE.min(equal_share)
}

fn check_actions(actions: &[Action], room: TabRoom) {
    let mut window = Window::new(room);
    for action in actions {
        window.perform(action);
        window.check();
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn every_pane_is_there_exactly_once_and_every_share_within_limits(actions in any_actions()) {
        check_actions(&actions, ROOMY);
    }

    #[test]
    fn the_same_holds_in_a_small_window_that_refuses_some_splits(actions in any_actions()) {
        check_actions(&actions, NARROW);
    }
}
