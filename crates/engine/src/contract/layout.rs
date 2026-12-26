use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::agents::AgentId;
use super::colours::{Colour, ColourChanges};
use super::identifiers::{GroupId, PaneId, TabId};
use super::shells::ShellId;
use super::stored_layouts::StoredLayoutId;

const DEFAULT_TAB_BAR_WIDTH: f64 = 248.0;
const HALF: f64 = 0.5;

pub const GROUP_COLOURS: [Colour; 6] = [
    Colour::from_hex(0x4aa8d8),
    Colour::from_hex(0xe58a3c),
    Colour::from_hex(0xa583e0),
    Colour::from_hex(0x45a868),
    Colour::from_hex(0xd9598c),
    Colour::from_hex(0x8b929e),
];

named_choices! {
    pub enum TabIcon {
        Prompt => "prompt",
        Server => "server",
        Globe => "globe",
        Flask => "flask",
        Box => "box",
        Database => "database",
        Wrench => "wrench",
        Book => "book",
    }
}

named_choices! {
    pub enum NameOrigin {
        Automatic => "automatic",
        Person => "person",
    }
}

named_choices! {
    #[derive(Default)]
    pub enum TabBarMode {
        #[default]
        Automatic => "automatic",
        Open => "open",
        Icons => "icons",
    }
}

named_choices! {
    pub enum SplitDirection {
        SideBySide => "side_by_side",
        Stacked => "stacked",
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Layout {
    pub window: Option<WindowPlacement>,
    pub tab_bar: TabBarLayout,
    pub active_tab: Option<TabId>,
    pub groups: Vec<Group>,
    pub tabs: Vec<Tab>,
    pub loaded_from: Option<StoredLayoutId>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct WindowPlacement {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
    pub is_maximised: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct TabBarLayout {
    pub width: f64,
    pub mode: TabBarMode,
}

impl Default for TabBarLayout {
    fn default() -> Self {
        Self {
            width: DEFAULT_TAB_BAR_WIDTH,
            mode: TabBarMode::default(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Group {
    pub id: GroupId,
    pub name: String,
    pub colour: Colour,
    #[serde(default)]
    pub is_folded: bool,
    #[serde(default)]
    pub colors: ColourChanges,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Tab {
    pub id: TabId,
    pub name: String,
    #[serde(default)]
    pub name_origin: Option<NameOrigin>,
    pub icon: Option<TabIcon>,
    pub group: Option<GroupId>,
    #[serde(default)]
    pub lists_panes: bool,
    pub focused_pane: PaneId,
    #[serde(skip)]
    pub zoomed_pane: Option<PaneId>,
    #[serde(default)]
    pub colors: ColourChanges,
    pub splits: SplitTree,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ColourOwner {
    Group(GroupId),
    Tab(TabId),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OwnColours {
    pub owner: ColourOwner,
    pub colours: ColourChanges,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SplitTree {
    Pane(LayoutPane),
    Split(Box<Split>),
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LayoutPane {
    pub id: PaneId,
    pub shell: ShellId,
    pub folder: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<PaneAgent>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PaneAgent {
    pub agent: AgentId,
    pub launcher: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login_folder: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_session: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Split {
    pub direction: SplitDirection,
    pub first_share: f64,
    pub first: SplitTree,
    pub second: SplitTree,
}

impl Split {
    pub const fn in_half(direction: SplitDirection, first: SplitTree, second: SplitTree) -> Self {
        Self {
            direction,
            first_share: HALF,
            first,
            second,
        }
    }
}
