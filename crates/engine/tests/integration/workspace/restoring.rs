use std::path::PathBuf;

use omegaterm_engine::contract::colours::ColourChanges;
use omegaterm_engine::contract::identifiers::{GroupId, PaneId, TabId};
use omegaterm_engine::contract::layout::{
    GROUP_COLOURS, Group, Layout, LayoutPane, Split, SplitDirection, SplitTree, Tab,
};
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::workspace::state::Workspace;

use super::support::{active_panes, existing_folder, focused, home, new_panes, tab_names};

fn saved_pane(number: u64, folder: PathBuf) -> SplitTree {
    SplitTree::Pane(LayoutPane {
        id: PaneId::from_number(number),
        shell: ShellId::Bash,
        folder,
        agent: None,
    })
}

fn saved_tab(number: u64, splits: SplitTree) -> Tab {
    Tab {
        id: TabId::from_number(number),
        name: format!("tab {number}"),
        name_origin: None,
        icon: None,
        group: Some(GroupId::from_number(5)),
        lists_panes: false,
        focused_pane: PaneId::from_number(2),
        zoomed_pane: None,
        colors: ColourChanges::new(),
        splits,
    }
}

fn saved_layout() -> Layout {
    let splits = Split {
        first_share: 7.5,
        ..Split::in_half(
            SplitDirection::SideBySide,
            saved_pane(1, existing_folder()),
            saved_pane(2, "a/folder/that/is/gone".into()),
        )
    };
    Layout {
        active_tab: Some(TabId::from_number(2)),
        groups: vec![Group {
            id: GroupId::from_number(5),
            name: "Servers".into(),
            colour: GROUP_COLOURS[2],
            is_folded: true,
            colors: ColourChanges::new(),
        }],
        tabs: vec![
            saved_tab(1, saved_pane(1, home())),
            saved_tab(2, SplitTree::Split(Box::new(splits))),
        ],
        ..Layout::default()
    }
}

#[test]
fn only_single_pane_tabs_reset_to_the_expanded_default_on_restore() {
    let restored = Workspace::restore(&saved_layout(), new_panes());
    let tabs = &restored.workspace.layout().tabs;

    assert!(tabs[0].lists_panes);
    assert!(!tabs[1].lists_panes);
}

#[test]
fn a_restored_layout_starts_every_pane_again() {
    let step = Workspace::restore(&saved_layout(), new_panes());

    let started: Vec<PaneId> = step
        .panes_to_start
        .iter()
        .map(|launch| launch.pane)
        .collect();
    assert_eq!(started, step.workspace.all_panes());
    assert_eq!(started.len(), 3);
    assert!(step.panes_to_stop.is_empty());
    assert_eq!(step.workspace.active_tab().unwrap().name, "tab 2");
    assert_eq!(focused(&step.workspace), active_panes(&step.workspace)[1]);
}

#[test]
fn a_restored_layout_never_reuses_a_name_that_is_taken_since_the_start() {
    let taken = PaneId::unique();
    let mut saved = saved_layout();
    saved.tabs.truncate(1);
    saved.tabs[0].splits = saved_pane(taken.number(), home());

    let step = Workspace::restore(&saved, new_panes());

    assert_ne!(focused(&step.workspace), taken);
}

#[test]
fn a_folder_that_is_gone_becomes_the_home_folder() {
    let step = Workspace::restore(&saved_layout(), new_panes());

    let folders: Vec<PathBuf> = step
        .panes_to_start
        .into_iter()
        .map(|launch| launch.folder)
        .collect();
    assert_eq!(folders, [home(), existing_folder(), home()]);
}

#[test]
fn a_folded_group_stays_folded_and_keeps_its_tabs() {
    let workspace = Workspace::restore(&saved_layout(), new_panes()).workspace;

    let group = &workspace.layout().groups[0];
    assert!(group.is_folded);
    assert_eq!(group.name, "Servers");
    assert_eq!(workspace.tabs_in_group(Some(group.id)).len(), 2);
}

#[test]
fn shares_and_widths_outside_the_limits_are_corrected() {
    let mut saved = saved_layout();
    saved.tab_bar.width = 4000.0;

    let workspace = Workspace::restore(&saved, new_panes()).workspace;

    let areas = workspace.active_tab().unwrap().splits.pane_areas();
    assert!((areas[0].area.width - 0.88).abs() < 1e-9);
    assert!((workspace.layout().tab_bar.width - 360.0).abs() < f64::EPSILON);
}

#[test]
fn names_that_point_nowhere_are_corrected() {
    let mut saved = saved_layout();
    saved.active_tab = Some(TabId::from_number(99));
    saved.groups.clear();
    saved.tabs[0].focused_pane = PaneId::from_number(99);

    let workspace = Workspace::restore(&saved, new_panes()).workspace;

    assert_eq!(workspace.active_tab().unwrap().name, "tab 1");
    assert_eq!(workspace.active_group(), None);
    assert_eq!(focused(&workspace), active_panes(&workspace)[0]);
}

#[test]
fn an_empty_layout_opens_one_tab() {
    let step = Workspace::restore(&Layout::default(), new_panes());

    assert_eq!(tab_names(&step.workspace), ["zsh"]);
    assert_eq!(step.panes_to_start.len(), 1);
    assert_eq!(step.panes_to_start[0].shell, ShellId::Zsh);
    assert_eq!(step.panes_to_start[0].folder, home());
}

#[test]
fn the_folders_that_are_gone_are_known_before_restoring() {
    let gone = PathBuf::from("a/folder/that/is/gone");
    assert_eq!(saved_layout().missing_folders(), [gone]);
    assert!(Layout::default().missing_folders().is_empty());
}

#[test]
fn a_folder_in_linux_is_never_called_gone() {
    let mut layout = saved_layout();
    layout.tabs = vec![saved_tab(
        3,
        SplitTree::Pane(LayoutPane {
            id: PaneId::from_number(1),
            shell: ShellId::Wsl("Ubuntu".into()),
            folder: "/home/someone".into(),
            agent: None,
        }),
    )];
    assert!(layout.missing_folders().is_empty());
}
