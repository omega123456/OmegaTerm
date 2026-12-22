use std::env;
use std::path::PathBuf;

use omegaterm_engine::contract::identifiers::{GroupId, PaneId, TabId};
use omegaterm_engine::contract::layout::{Layout, SplitTree};
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::workspace::panes::PanePlacement;
use omegaterm_engine::workspace::split_tree::{Edge, Neighbour};
use omegaterm_engine::workspace::state::{NewPaneDefaults, Workspace};
use omegaterm_engine::workspace::tab_room::{CellSpan, TabRoom};

pub const ROOMY: TabRoom = room(10_000.0, 5000.0);

pub const fn room(columns: f64, rows: f64) -> TabRoom {
    TabRoom {
        whole_tab: CellSpan { columns, rows },
        lost_in_each_pane: CellSpan {
            columns: 0.0,
            rows: 0.0,
        },
    }
}

pub fn home() -> PathBuf {
    env::temp_dir()
}

pub fn existing_folder() -> PathBuf {
    env::current_dir().unwrap()
}

pub fn new_panes() -> NewPaneDefaults {
    NewPaneDefaults {
        shell: ShellId::Zsh,
        home: home(),
    }
}

pub fn new_workspace() -> Workspace {
    Workspace::restore(&Layout::default(), new_panes()).workspace
}

pub fn beside(pane: PaneId, edge: Edge) -> PanePlacement {
    PanePlacement {
        neighbour: Neighbour { pane, edge },
        room: ROOMY,
    }
}

pub fn split(workspace: &Workspace, pane: PaneId, edge: Edge) -> Workspace {
    workspace.split_pane(beside(pane, edge)).unwrap().workspace
}

pub fn active_tab(workspace: &Workspace) -> TabId {
    workspace.active_tab().unwrap().id
}

pub fn active_splits(workspace: &Workspace) -> SplitTree {
    workspace.active_tab().unwrap().splits.clone()
}

pub fn focused(workspace: &Workspace) -> PaneId {
    workspace.focused_pane().unwrap().id
}

pub fn active_panes(workspace: &Workspace) -> Vec<PaneId> {
    active_splits(workspace).pane_ids()
}

pub fn tab_names(workspace: &Workspace) -> Vec<&str> {
    workspace
        .tabs_in_shown_order()
        .into_iter()
        .map(|tab| tab.name.as_str())
        .collect()
}

pub fn with_named_tabs(names: &[&str]) -> Workspace {
    let first = new_workspace();
    let named = first.with_renamed_tab(active_tab(&first), names[0]);
    names[1..].iter().fold(named, |workspace, name| {
        let opened = workspace.open_tab(&ShellId::Zsh, None).workspace;
        opened.with_renamed_tab(active_tab(&opened), name)
    })
}

pub fn tab_called(workspace: &Workspace, name: &str) -> TabId {
    workspace
        .layout()
        .tabs
        .iter()
        .find(|tab| tab.name == name)
        .unwrap()
        .id
}

pub fn last_group(workspace: &Workspace) -> GroupId {
    workspace.layout().groups.last().unwrap().id
}
