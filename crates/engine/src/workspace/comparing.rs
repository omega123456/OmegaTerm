use std::path::PathBuf;

use crate::contract::identifiers::{GroupId, PaneId, TabId};
use crate::contract::layout::{Group, Layout, LayoutPane, NameOrigin, Tab};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Folders {
    Compared,
    Ignored,
}

impl Layout {
    pub fn has_same_content_as(&self, other: &Self) -> bool {
        self.comparable(Folders::Compared) == other.comparable(Folders::Compared)
    }

    pub fn has_same_arrangement_as(&self, other: &Self) -> bool {
        self.comparable(Folders::Ignored) == other.comparable(Folders::Ignored)
    }

    fn comparable(&self, folders: Folders) -> Self {
        let group_numbers = self.groups.iter().zip(0..);
        let groups = group_numbers.map(|(group, number)| comparable_group(group, number));
        let tabs = self.tabs.iter().map(|tab| Tab {
            group: self.comparable_group_of(tab),
            ..comparable_tab(tab, folders)
        });
        Self {
            groups: groups.collect(),
            tabs: tabs.collect(),
            ..Self::default()
        }
    }

    fn comparable_group_of(&self, tab: &Tab) -> Option<GroupId> {
        self.groups
            .iter()
            .zip(0..)
            .find(|(group, _)| Some(group.id) == tab.group)
            .map(|(_, number)| GroupId::from_number(number))
    }
}

fn comparable_group(group: &Group, number: u64) -> Group {
    Group {
        id: GroupId::from_number(number),
        is_folded: false,
        ..group.clone()
    }
}

fn comparable_tab(tab: &Tab, folders: Folders) -> Tab {
    let name_origin = tab.name_origin();
    let name = match name_origin {
        NameOrigin::Automatic => String::new(),
        NameOrigin::Person => tab.name.clone(),
    };
    Tab {
        id: TabId::from_number(0),
        name,
        name_origin: Some(name_origin),
        lists_panes: false,
        focused_pane: PaneId::from_number(0),
        zoomed_pane: None,
        splits: tab
            .splits
            .with_each_pane(&|pane| comparable_pane(pane, folders)),
        ..tab.clone()
    }
}

fn comparable_pane(pane: &LayoutPane, folders: Folders) -> LayoutPane {
    let folder = match folders {
        Folders::Compared => pane.folder.clone(),
        Folders::Ignored => PathBuf::new(),
    };
    LayoutPane {
        id: PaneId::from_number(0),
        shell: pane.shell.clone(),
        folder,
        agent: None,
    }
}
