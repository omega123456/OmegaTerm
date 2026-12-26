use std::path::{Path, PathBuf};

use crate::contract::colours::ColourChanges;
use crate::contract::identifiers::{GroupId, PaneId, TabId};
use crate::contract::layout::{
    ColourOwner, Group, Layout, LayoutPane, OwnColours, SplitTree, Tab, TabBarLayout, TabBarMode,
    WindowPlacement,
};
use crate::contract::shells::{PaneLaunch, ShellId};

use super::reopening::JustClosed;

pub const NARROWEST_TAB_BAR: f64 = 180.0;
pub const WIDEST_TAB_BAR: f64 = 360.0;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NewPaneDefaults {
    pub shell: ShellId,
    pub home: PathBuf,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Workspace {
    pub(super) layout: Layout,
    pub(super) new_panes: NewPaneDefaults,
    pub(super) just_closed: Option<JustClosed>,
}

#[derive(Clone, Debug, PartialEq)]
#[must_use = "the panes have to be started and stopped"]
pub struct WorkspaceStep {
    pub workspace: Workspace,
    pub panes_to_start: Vec<PaneLaunch>,
    pub panes_to_stop: Vec<PaneId>,
}

impl From<Workspace> for WorkspaceStep {
    fn from(workspace: Workspace) -> Self {
        Self {
            workspace,
            panes_to_start: Vec::new(),
            panes_to_stop: Vec::new(),
        }
    }
}

impl NewPaneDefaults {
    pub(super) fn fresh_pane(&self, shell: &ShellId, folder: &Path) -> LayoutPane {
        LayoutPane {
            id: PaneId::unique(),
            shell: shell.clone(),
            folder: self.folder_for(shell, folder),
            agent: None,
        }
    }

    pub(super) fn fresh_copy_of(&self, pane: &LayoutPane) -> LayoutPane {
        self.fresh_pane(&pane.shell, &pane.folder)
    }

    fn folder_for(&self, shell: &ShellId, folder: &Path) -> PathBuf {
        if can_start_in(shell, folder) {
            return folder.into();
        }
        self.home.clone()
    }
}

pub(super) fn can_start_in(shell: &ShellId, folder: &Path) -> bool {
    let is_checked_by_the_shell = matches!(shell, ShellId::Wsl(_));
    is_checked_by_the_shell || folder.is_dir()
}

impl From<&LayoutPane> for PaneLaunch {
    fn from(pane: &LayoutPane) -> Self {
        Self {
            pane: pane.id,
            shell: pane.shell.clone(),
            folder: pane.folder.clone(),
            first_command: None,
            resumed_agent: pane.agent.clone(),
            is_agent_wanted_now: false,
        }
    }
}

pub(super) fn launches_of(splits: &SplitTree) -> Vec<PaneLaunch> {
    splits.panes().into_iter().map(PaneLaunch::from).collect()
}

impl Workspace {
    pub const fn layout(&self) -> &Layout {
        &self.layout
    }

    pub const fn default_shell(&self) -> &ShellId {
        &self.new_panes.shell
    }

    pub fn tab(&self, id: TabId) -> Option<&Tab> {
        self.layout.tabs.iter().find(|tab| tab.id == id)
    }

    pub fn group(&self, id: GroupId) -> Option<&Group> {
        self.layout.groups.iter().find(|group| group.id == id)
    }

    pub fn pane(&self, id: PaneId) -> Option<&LayoutPane> {
        self.tab_holding(id)?.splits.pane(id)
    }

    pub fn tab_holding(&self, pane: PaneId) -> Option<&Tab> {
        self.layout
            .tabs
            .iter()
            .find(|tab| tab.splits.contains(pane))
    }

    pub fn active_tab(&self) -> Option<&Tab> {
        self.tab(self.layout.active_tab?)
    }

    pub fn active_group(&self) -> Option<GroupId> {
        self.active_tab()?.group
    }

    pub fn focused_pane(&self) -> Option<&LayoutPane> {
        let tab = self.active_tab()?;
        tab.splits.pane(tab.focused_pane)
    }

    pub fn visible_panes(&self) -> Vec<PaneId> {
        self.active_tab()
            .map(Tab::visible_panes)
            .unwrap_or_default()
    }

    pub fn all_panes(&self) -> Vec<PaneId> {
        self.tabs_in_shown_order()
            .into_iter()
            .flat_map(|tab| tab.splits.pane_ids())
            .collect()
    }

    pub fn tabs_in_group(&self, group: Option<GroupId>) -> Vec<&Tab> {
        self.layout
            .tabs
            .iter()
            .filter(|tab| tab.group == group)
            .collect()
    }

    pub fn tabs_in_shown_order(&self) -> Vec<&Tab> {
        self.layout
            .groups
            .iter()
            .map(|group| Some(group.id))
            .chain([None])
            .flat_map(|group| self.tabs_in_group(group))
            .collect()
    }

    pub fn own_colours(&self, owner: ColourOwner) -> Option<OwnColours> {
        let colours = match owner {
            ColourOwner::Group(group) => self.group(group)?.colors.clone(),
            ColourOwner::Tab(tab) => self.tab(tab)?.colors.clone(),
        };
        Some(OwnColours { owner, colours })
    }

    pub fn colour_changes_from_group_to_tab(&self, tab: TabId) -> Vec<&ColourChanges> {
        let tab = self.tab(tab);
        let group = tab
            .and_then(|tab| tab.group)
            .and_then(|group| self.group(group));
        let group_changes = group.map(|group| &group.colors);
        group_changes
            .into_iter()
            .chain(tab.map(|tab| &tab.colors))
            .collect()
    }

    pub fn with_default_shell(&self, shell: ShellId) -> Self {
        let mut next = self.clone();
        next.new_panes.shell = shell;
        next
    }

    pub fn with_window(&self, placement: WindowPlacement) -> Self {
        let mut next = self.clone();
        next.layout.window = Some(placement);
        next
    }

    pub fn with_tab_bar_width(&self, width: f64) -> Self {
        let mut next = self.clone();
        next.layout.tab_bar = next.layout.tab_bar.with_width(width);
        next
    }

    pub fn with_tab_bar_mode(&self, mode: TabBarMode) -> Self {
        let mut next = self.clone();
        next.layout.tab_bar.mode = mode;
        next
    }

    pub fn with_own_colours(&self, own: OwnColours) -> Self {
        match own.owner {
            ColourOwner::Group(group) => {
                self.with_group_change(group, |group| group.colors = own.colours)
            }
            ColourOwner::Tab(tab) => self.with_tab_change(tab, |tab| tab.colors = own.colours),
        }
    }

    pub(super) fn with_tab_change(&self, tab: TabId, change: impl FnOnce(&mut Tab)) -> Self {
        let mut next = self.clone();
        next.layout
            .tabs
            .iter_mut()
            .find(|candidate| candidate.id == tab)
            .map(change);
        next
    }

    pub(super) fn with_group_change(
        &self,
        group: GroupId,
        change: impl FnOnce(&mut Group),
    ) -> Self {
        let mut next = self.clone();
        next.layout
            .groups
            .iter_mut()
            .find(|candidate| candidate.id == group)
            .map(change);
        next
    }
}

impl Tab {
    fn visible_panes(&self) -> Vec<PaneId> {
        self.zoomed_pane
            .map_or_else(|| self.splits.pane_ids(), |zoomed| vec![zoomed])
    }

    pub(super) fn with_new_panes(&self, new_pane: &impl Fn(&LayoutPane) -> LayoutPane) -> Self {
        let focused_position = self
            .splits
            .pane_ids()
            .iter()
            .position(|pane| *pane == self.focused_pane)
            .unwrap_or_default();
        let splits = self.splits.with_each_pane(new_pane);
        Self {
            focused_pane: splits.pane_ids()[focused_position],
            zoomed_pane: None,
            splits,
            ..self.clone()
        }
    }
}

impl TabBarLayout {
    pub(super) fn with_width(self, width: f64) -> Self {
        if !width.is_finite() {
            return self;
        }
        Self {
            width: width.clamp(NARROWEST_TAB_BAR, WIDEST_TAB_BAR),
            ..self
        }
    }
}
