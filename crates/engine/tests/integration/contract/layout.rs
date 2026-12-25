use std::path::PathBuf;

use omegaterm_engine::contract::colours::ColourChanges;
use omegaterm_engine::contract::identifiers::{GroupId, PaneId, TabId};
use omegaterm_engine::contract::layout::{
    GROUP_COLOURS, Group, Layout, LayoutPane, NameOrigin, Split, SplitDirection, SplitTree, Tab,
    TabBarMode, TabIcon,
};
use omegaterm_engine::contract::shells::ShellId;

fn pane(number: u64) -> SplitTree {
    SplitTree::Pane(LayoutPane {
        id: PaneId::from_number(number),
        shell: ShellId::Zsh,
        folder: PathBuf::from("/tmp"),
        agent: None,
    })
}

fn layout_with_nested_splits() -> Layout {
    let right_side = Split::in_half(SplitDirection::Stacked, pane(2), pane(3));
    let splits = Split::in_half(
        SplitDirection::SideBySide,
        pane(1),
        SplitTree::Split(Box::new(right_side)),
    );
    Layout {
        active_tab: Some(TabId::from_number(1)),
        groups: vec![Group {
            id: GroupId::from_number(1),
            name: "Servers".into(),
            colour: GROUP_COLOURS[2],
            is_folded: true,
            colors: ColourChanges::new(),
        }],
        tabs: vec![Tab {
            id: TabId::from_number(1),
            name: "Tab bar".into(),
            name_origin: Some(NameOrigin::Person),
            icon: Some(TabIcon::Wrench),
            group: Some(GroupId::from_number(1)),
            lists_panes: true,
            focused_pane: PaneId::from_number(3),
            zoomed_pane: None,
            colors: ColourChanges::new(),
            splits: SplitTree::Split(Box::new(splits)),
        }],
        ..Layout::default()
    }
}

#[test]
fn a_new_layout_has_the_usual_tab_bar_and_nothing_in_it() {
    let layout = Layout::default();

    assert!((layout.tab_bar.width - 248.0).abs() < f64::EPSILON);
    assert_eq!(layout.tab_bar.mode, TabBarMode::Automatic);
    assert_eq!(layout.window, None);
    assert!(layout.tabs.is_empty());
    assert!(layout.groups.is_empty());
}

#[test]
fn a_layout_can_be_written_as_toml_and_read_back() {
    let layout = layout_with_nested_splits();
    let text = toml_edit::ser::to_string_pretty(&layout).unwrap();

    assert_eq!(toml_edit::de::from_str::<Layout>(&text).unwrap(), layout);
}

#[test]
fn a_zoomed_pane_is_not_remembered() {
    let mut layout = layout_with_nested_splits();
    layout.tabs[0].zoomed_pane = Some(PaneId::from_number(2));
    let text = toml_edit::ser::to_string(&layout).unwrap();
    let restored: Layout = toml_edit::de::from_str(&text).unwrap();

    assert_eq!(restored.tabs[0].zoomed_pane, None);
}
