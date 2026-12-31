use crate::contract::shells::Platform;
use crate::contract::shortcuts::{KeyCombination, ShortcutAction};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShortcutGroup {
    Panes,
    Tabs,
    Agents,
    Text,
    Window,
}

impl ShortcutGroup {
    pub const ALL: [Self; 5] = [
        Self::Panes,
        Self::Tabs,
        Self::Agents,
        Self::Text,
        Self::Window,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Panes => "Panes",
            Self::Tabs => "Tabs",
            Self::Agents => "Agents",
            Self::Text => "Text",
            Self::Window => "Window",
        }
    }

    pub fn actions(self) -> Vec<ShortcutAction> {
        let mut actions: Vec<ShortcutAction> = ShortcutAction::ALL
            .iter()
            .copied()
            .filter(|action| !action.is_retired())
            .filter(|action| action.group() == self)
            .collect();
        actions.sort_by_key(|action| action.listed_with());
        actions
    }
}

impl ShortcutAction {
    pub const fn is_retired(self) -> bool {
        matches!(self, Self::DuplicatePane | Self::NewAgent)
    }

    const fn listed_with(self) -> Self {
        match self {
            Self::FindNext | Self::FindPrevious => Self::Find,
            Self::SplitRightHere | Self::SplitDownHere => Self::SplitDown,
            _ => self,
        }
    }

    pub fn default_keys(self, platform: Platform) -> Option<KeyCombination> {
        KeyCombination::read(self.default_keys_text(platform), platform)
    }

    pub const fn default_keys_text(self, platform: Platform) -> &'static str {
        match platform {
            Platform::Mac => self.mac_keys_text(),
            Platform::Windows => self.windows_keys_text(),
        }
    }

    pub const fn group(self) -> ShortcutGroup {
        match self {
            Self::SplitRight
            | Self::SplitDown
            | Self::DuplicatePane
            | Self::ClosePane
            | Self::Zoom
            | Self::EqualPanes
            | Self::FocusLeft
            | Self::FocusRight
            | Self::FocusUp
            | Self::FocusDown
            | Self::ResizeLeft
            | Self::ResizeRight
            | Self::ResizeUp
            | Self::ResizeDown
            | Self::ProjectCommands
            | Self::SplitRightInWorktree
            | Self::SplitDownInWorktree
            | Self::SplitRightHere
            | Self::SplitDownHere
            | Self::ClosePaneAndRemoveWorktree
            | Self::MovePaneToOwnTab => ShortcutGroup::Panes,
            Self::NewTerminal
            | Self::DuplicateTab
            | Self::CloseTab
            | Self::ReopenClosed
            | Self::NextTab
            | Self::PreviousTab
            | Self::RenameTab
            | Self::Sidebar
            | Self::NewWorktree
            | Self::NewGroup
            | Self::MoveTabToNewGroup => ShortcutGroup::Tabs,
            Self::NewAgent | Self::NextWaiting | Self::Notifications | Self::AgentOverview => {
                ShortcutGroup::Agents
            }
            Self::Copy
            | Self::Paste
            | Self::Find
            | Self::FindNext
            | Self::FindPrevious
            | Self::ScrollToBottom
            | Self::BiggerText
            | Self::SmallerText => ShortcutGroup::Text,
            Self::Settings
            | Self::ShowLayouts
            | Self::SaveLayout
            | Self::ShowSnapshots
            | Self::TakeSnapshot
            | Self::CleanUpWorktrees
            | Self::CommandPalette => ShortcutGroup::Window,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::SplitRight => "Split right",
            Self::SplitDown => "Split down",
            Self::DuplicatePane => "Duplicate pane",
            Self::ClosePane => "Close pane",
            Self::Zoom => "Zoom pane, and back",
            Self::EqualPanes => "Make panes equal",
            Self::FocusLeft => "Go to pane on the left",
            Self::FocusRight => "Go to pane on the right",
            Self::FocusUp => "Go to pane above",
            Self::FocusDown => "Go to pane below",
            Self::ResizeLeft => "Move divider left",
            Self::ResizeRight => "Move divider right",
            Self::ResizeUp => "Move divider up",
            Self::ResizeDown => "Move divider down",
            Self::NewTerminal => "New terminal tab",
            Self::DuplicateTab => "Duplicate tab",
            Self::CloseTab => "Close tab",
            Self::ReopenClosed => "Reopen what you just closed",
            Self::NextTab => "Next tab",
            Self::PreviousTab => "Previous tab",
            Self::RenameTab => "Rename tab",
            Self::Sidebar => "Shrink the tab bar to icons",
            Self::NewAgent => "New agent tab",
            Self::NextWaiting => "Go to the next waiting agent",
            Self::Notifications => "Show notifications",
            Self::AgentOverview => "Agent overview",
            Self::Copy => "Copy",
            Self::Paste => "Paste",
            Self::Find => "Find in this pane",
            Self::FindNext => "Find next",
            Self::FindPrevious => "Find previous",
            Self::ScrollToBottom => "Scroll to bottom",
            Self::BiggerText => "Bigger text",
            Self::SmallerText => "Smaller text",
            Self::Settings => "Settings",
            Self::ShowLayouts => "Show layouts",
            Self::SaveLayout => "Save layout",
            Self::ShowSnapshots => "Show snapshots",
            Self::TakeSnapshot => "Take snapshot",
            Self::ProjectCommands => "Project commands",
            Self::NewWorktree => "New worktree",
            Self::SplitRightInWorktree => "Split right in a new worktree",
            Self::SplitDownInWorktree => "Split down in a new worktree",
            Self::CleanUpWorktrees => "Clean up worktrees",
            Self::ClosePaneAndRemoveWorktree => "Close pane and remove worktree",
            Self::MovePaneToOwnTab => "Move to its own tab",
            Self::NewGroup => "New group",
            Self::MoveTabToNewGroup => "Move to a new group",
            Self::CommandPalette => "Command palette",
            Self::SplitRightHere => "Split right on this computer",
            Self::SplitDownHere => "Split down on this computer",
        }
    }

    const fn mac_keys_text(self) -> &'static str {
        match self {
            Self::SplitRight => "Cmd+D",
            Self::SplitDown => "Cmd+Shift+D",
            Self::DuplicatePane => "",
            Self::ClosePane => "Cmd+W",
            Self::Zoom => "Cmd+Shift+Enter",
            Self::EqualPanes => "Cmd+Option+0",
            Self::FocusLeft => "Cmd+Option+Left",
            Self::FocusRight => "Cmd+Option+Right",
            Self::FocusUp => "Cmd+Option+Up",
            Self::FocusDown => "Cmd+Option+Down",
            Self::ResizeLeft => "Cmd+Ctrl+Left",
            Self::ResizeRight => "Cmd+Ctrl+Right",
            Self::ResizeUp => "Cmd+Ctrl+Up",
            Self::ResizeDown => "Cmd+Ctrl+Down",
            Self::NewTerminal => "Cmd+T",
            Self::DuplicateTab => "Cmd+Option+T",
            Self::CloseTab => "Cmd+Shift+W",
            Self::ReopenClosed => "Cmd+Shift+T",
            Self::NextTab => "Cmd+Shift+]",
            Self::PreviousTab => "Cmd+Shift+[",
            Self::RenameTab => "Cmd+Shift+R",
            Self::Sidebar => "Cmd+B",
            Self::NewAgent => "",
            Self::NextWaiting => "Cmd+Shift+U",
            Self::Notifications => "Cmd+I",
            Self::AgentOverview => "Cmd+Shift+J",
            Self::Copy => "Cmd+C",
            Self::Paste => "Cmd+V",
            Self::Find => "Cmd+F",
            Self::BiggerText => "Cmd+=",
            Self::SmallerText => "Cmd+-",
            Self::Settings => "Cmd+,",
            Self::ShowLayouts
            | Self::SaveLayout
            | Self::ShowSnapshots
            | Self::TakeSnapshot
            | Self::NewWorktree
            | Self::SplitRightInWorktree
            | Self::SplitDownInWorktree
            | Self::CleanUpWorktrees
            | Self::ClosePaneAndRemoveWorktree
            | Self::MovePaneToOwnTab
            | Self::NewGroup
            | Self::MoveTabToNewGroup
            | Self::ProjectCommands
            | Self::SplitRightHere
            | Self::SplitDownHere => "",
            Self::CommandPalette => "Cmd+Shift+P",
            Self::FindNext => "Cmd+G",
            Self::FindPrevious => "Cmd+Shift+G",
            Self::ScrollToBottom => "Cmd+End",
        }
    }

    const fn windows_keys_text(self) -> &'static str {
        match self {
            Self::SplitRight => "Ctrl+Shift+D",
            Self::SplitDown => "Ctrl+Shift+E",
            Self::DuplicatePane => "",
            Self::ClosePane => "Ctrl+Shift+W",
            Self::Zoom => "Ctrl+Shift+Enter",
            Self::EqualPanes => "Alt+Shift+0",
            Self::FocusLeft => "Ctrl+Alt+Left",
            Self::FocusRight => "Ctrl+Alt+Right",
            Self::FocusUp => "Ctrl+Alt+Up",
            Self::FocusDown => "Ctrl+Alt+Down",
            Self::ResizeLeft => "Ctrl+Alt+Shift+Left",
            Self::ResizeRight => "Ctrl+Alt+Shift+Right",
            Self::ResizeUp => "Ctrl+Alt+Shift+Up",
            Self::ResizeDown => "Ctrl+Alt+Shift+Down",
            Self::NewTerminal => "Ctrl+Shift+T",
            Self::DuplicateTab => "Alt+Shift+T",
            Self::CloseTab => "Alt+Shift+W",
            Self::ReopenClosed => "Alt+Shift+Z",
            Self::NextTab => "Ctrl+Tab",
            Self::PreviousTab => "Ctrl+Shift+Tab",
            Self::RenameTab => "Ctrl+Shift+R",
            Self::Sidebar => "Ctrl+Shift+B",
            Self::NewAgent => "",
            Self::NextWaiting => "Ctrl+Shift+U",
            Self::Notifications => "Ctrl+Shift+I",
            Self::AgentOverview => "Ctrl+Shift+J",
            Self::Copy => "Ctrl+Shift+C",
            Self::Paste => "Ctrl+Shift+V",
            Self::Find => "Ctrl+Shift+F",
            Self::BiggerText => "Ctrl+=",
            Self::SmallerText => "Ctrl+-",
            Self::Settings => "Ctrl+,",
            Self::ShowLayouts
            | Self::SaveLayout
            | Self::ShowSnapshots
            | Self::TakeSnapshot
            | Self::NewWorktree
            | Self::SplitRightInWorktree
            | Self::SplitDownInWorktree
            | Self::CleanUpWorktrees
            | Self::ClosePaneAndRemoveWorktree
            | Self::MovePaneToOwnTab
            | Self::NewGroup
            | Self::MoveTabToNewGroup
            | Self::ProjectCommands
            | Self::SplitRightHere
            | Self::SplitDownHere => "",
            Self::CommandPalette => "Ctrl+Shift+P",
            Self::FindNext => "F3",
            Self::FindPrevious => "Shift+F3",
            Self::ScrollToBottom => "Ctrl+Shift+End",
        }
    }
}
