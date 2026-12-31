use std::collections::BTreeMap;

use enum_map::EnumMap;

use super::input::{Key, Modifiers};
use super::shells::Platform;

pub type ShortcutChanges = EnumMap<Platform, BTreeMap<ShortcutAction, Option<KeyCombination>>>;

named_choices! {
    pub enum ShortcutAction {
        SplitRight => "split_right",
        SplitDown => "split_down",
        DuplicatePane => "duplicate_pane",
        ClosePane => "close_pane",
        Zoom => "zoom",
        EqualPanes => "equal_panes",
        FocusLeft => "focus_left",
        FocusRight => "focus_right",
        FocusUp => "focus_up",
        FocusDown => "focus_down",
        ResizeLeft => "resize_left",
        ResizeRight => "resize_right",
        ResizeUp => "resize_up",
        ResizeDown => "resize_down",
        NewTerminal => "new_terminal",
        DuplicateTab => "duplicate_tab",
        CloseTab => "close_tab",
        ReopenClosed => "reopen_closed",
        NextTab => "next_tab",
        PreviousTab => "previous_tab",
        RenameTab => "rename_tab",
        Sidebar => "sidebar",
        NewAgent => "new_agent",
        NextWaiting => "next_waiting",
        Notifications => "notifications",
        Copy => "copy",
        Paste => "paste",
        Find => "find",
        BiggerText => "bigger_text",
        SmallerText => "smaller_text",
        Settings => "settings",
        ShowLayouts => "show_layouts",
        SaveLayout => "save_layout",
        ShowSnapshots => "show_snapshots",
        TakeSnapshot => "take_snapshot",
        AgentOverview => "agent_overview",
        ProjectCommands => "project_commands",
        FindNext => "find_next",
        FindPrevious => "find_previous",
        NewWorktree => "new_worktree",
        SplitRightInWorktree => "split_right_in_worktree",
        SplitDownInWorktree => "split_down_in_worktree",
        CleanUpWorktrees => "clean_up_worktrees",
        ClosePaneAndRemoveWorktree => "close_pane_and_remove_worktree",
        MovePaneToOwnTab => "move_pane_to_own_tab",
        NewGroup => "new_group",
        MoveTabToNewGroup => "move_tab_to_new_group",
        CommandPalette => "command_palette",
        SplitRightHere => "split_right_here",
        SplitDownHere => "split_down_here",
        ScrollToBottom => "scroll_to_bottom",
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct KeyCombination {
    pub modifiers: Modifiers,
    pub key: Key,
}
