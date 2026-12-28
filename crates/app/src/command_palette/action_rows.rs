use gpui::Svg;
use omegaterm_engine::contract::layout::TabIcon;
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::settings::shortcut_details::ShortcutGroup;

use crate::icons::{ControlIcon, control_icon, tab_icon};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActionPlace {
    Listed,
    OnlyInASearch,
    LeftOut,
}

pub const fn place_of_action(action: ShortcutAction) -> ActionPlace {
    match action {
        ShortcutAction::SplitRight
        | ShortcutAction::SplitDown
        | ShortcutAction::ClosePane
        | ShortcutAction::Zoom
        | ShortcutAction::EqualPanes
        | ShortcutAction::NewTerminal
        | ShortcutAction::DuplicateTab
        | ShortcutAction::CloseTab
        | ShortcutAction::ReopenClosed
        | ShortcutAction::RenameTab
        | ShortcutAction::Sidebar
        | ShortcutAction::Notifications
        | ShortcutAction::Find
        | ShortcutAction::BiggerText
        | ShortcutAction::SmallerText
        | ShortcutAction::Settings
        | ShortcutAction::ShowLayouts
        | ShortcutAction::SaveLayout
        | ShortcutAction::ShowSnapshots
        | ShortcutAction::TakeSnapshot
        | ShortcutAction::AgentOverview
        | ShortcutAction::NewWorktree
        | ShortcutAction::SplitRightInWorktree
        | ShortcutAction::SplitDownInWorktree
        | ShortcutAction::CleanUpWorktrees
        | ShortcutAction::ClosePaneAndRemoveWorktree
        | ShortcutAction::MovePaneToOwnTab
        | ShortcutAction::NewGroup
        | ShortcutAction::MoveTabToNewGroup => ActionPlace::Listed,
        ShortcutAction::FocusLeft
        | ShortcutAction::FocusRight
        | ShortcutAction::FocusUp
        | ShortcutAction::FocusDown
        | ShortcutAction::ResizeLeft
        | ShortcutAction::ResizeRight
        | ShortcutAction::ResizeUp
        | ShortcutAction::ResizeDown
        | ShortcutAction::NextTab
        | ShortcutAction::PreviousTab
        | ShortcutAction::NextWaiting
        | ShortcutAction::ProjectCommands => ActionPlace::OnlyInASearch,
        ShortcutAction::Copy
        | ShortcutAction::Paste
        | ShortcutAction::FindNext
        | ShortcutAction::FindPrevious
        | ShortcutAction::CommandPalette
        | ShortcutAction::DuplicatePane
        | ShortcutAction::NewAgent => ActionPlace::LeftOut,
    }
}

pub(super) fn offered_actions() -> impl Iterator<Item = ShortcutAction> {
    ShortcutGroup::ALL
        .into_iter()
        .flat_map(ShortcutGroup::actions)
        .filter(|action| place_of_action(*action) != ActionPlace::LeftOut)
}

pub(super) fn is_listed(action: ShortcutAction) -> bool {
    place_of_action(action) == ActionPlace::Listed
}

pub(super) const fn name_of_action(action: ShortcutAction) -> &'static str {
    match action {
        ShortcutAction::MovePaneToOwnTab => "Move pane to its own tab",
        ShortcutAction::MoveTabToNewGroup => "Move tab to a new group",
        _ => action.label(),
    }
}

pub(super) const fn words_related_to(action: ShortcutAction) -> &'static str {
    match action {
        ShortcutAction::NewWorktree
        | ShortcutAction::SplitRightInWorktree
        | ShortcutAction::SplitDownInWorktree => "git branch",
        ShortcutAction::CleanUpWorktrees | ShortcutAction::ClosePaneAndRemoveWorktree => {
            "git delete remove"
        }
        ShortcutAction::MovePaneToOwnTab => "break out",
        ShortcutAction::Zoom => "maximise full",
        ShortcutAction::EqualPanes => "resize balance",
        ShortcutAction::NewTerminal => "open shell",
        ShortcutAction::DuplicateTab => "copy",
        ShortcutAction::RenameTab => "name title",
        ShortcutAction::ReopenClosed => "undo",
        ShortcutAction::NewGroup | ShortcutAction::MoveTabToNewGroup => "tabs",
        ShortcutAction::Sidebar => "sidebar hide",
        ShortcutAction::Find => "search text",
        ShortcutAction::BiggerText | ShortcutAction::SmallerText => "font size zoom",
        ShortcutAction::AgentOverview => "claude codex",
        ShortcutAction::Notifications => "alerts",
        ShortcutAction::ShowLayouts => "load",
        ShortcutAction::SaveLayout => "store",
        ShortcutAction::ShowSnapshots => "history restore",
        ShortcutAction::TakeSnapshot => "save",
        ShortcutAction::Settings => "preferences options",
        ShortcutAction::ProjectCommands => "scripts",
        ShortcutAction::FocusLeft
        | ShortcutAction::FocusRight
        | ShortcutAction::FocusUp
        | ShortcutAction::FocusDown => "focus",
        ShortcutAction::ResizeLeft
        | ShortcutAction::ResizeRight
        | ShortcutAction::ResizeUp
        | ShortcutAction::ResizeDown => "resize",
        _ => "",
    }
}

pub(super) fn icon_of_action(action: ShortcutAction) -> Svg {
    if action == ShortcutAction::ProjectCommands {
        return tab_icon(TabIcon::Prompt);
    }
    control_icon(control_icon_of(action))
}

const fn control_icon_of(action: ShortcutAction) -> ControlIcon {
    match action {
        ShortcutAction::SplitRight => ControlIcon::SplitRight,
        ShortcutAction::SplitDown => ControlIcon::SplitDown,
        ShortcutAction::NewWorktree
        | ShortcutAction::SplitRightInWorktree
        | ShortcutAction::SplitDownInWorktree
        | ShortcutAction::CleanUpWorktrees
        | ShortcutAction::ClosePaneAndRemoveWorktree => ControlIcon::Branch,
        ShortcutAction::Zoom => ControlIcon::Zoom,
        ShortcutAction::ClosePane | ShortcutAction::CloseTab => ControlIcon::Close,
        ShortcutAction::NewTerminal
        | ShortcutAction::DuplicateTab
        | ShortcutAction::MovePaneToOwnTab
        | ShortcutAction::NewGroup
        | ShortcutAction::MoveTabToNewGroup => ControlIcon::Plus,
        ShortcutAction::ReopenClosed => ControlIcon::Reset,
        ShortcutAction::Sidebar => ControlIcon::Sidebar,
        ShortcutAction::Find => ControlIcon::Search,
        ShortcutAction::AgentOverview | ShortcutAction::NextWaiting => ControlIcon::Robot,
        ShortcutAction::Notifications => ControlIcon::Bell,
        ShortcutAction::EqualPanes | ShortcutAction::ShowLayouts | ShortcutAction::SaveLayout => {
            ControlIcon::Layouts
        }
        ShortcutAction::ShowSnapshots | ShortcutAction::TakeSnapshot => ControlIcon::Snapshots,
        ShortcutAction::Settings => ControlIcon::Sliders,
        _ => ControlIcon::More,
    }
}
