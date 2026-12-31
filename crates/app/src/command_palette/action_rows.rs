use gpui::{SharedString, Svg, Transformation, percentage};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::TabIcon;
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::settings::shortcut_details::ShortcutGroup;

use crate::application::server_splits::ActionName;
use crate::application::state::Application;
use crate::icons::{ControlIcon, control_icon, tab_icon};

const QUARTER_TURN: f32 = 0.25;

#[derive(Clone, Debug)]
pub(super) struct ActionRow {
    pub action: ShortcutAction,
    pub name: SharedString,
}

#[derive(Clone, Copy)]
pub(super) struct ActionSource<'source> {
    pub application: &'source Application,
    pub pane: Option<PaneId>,
}

impl ActionSource<'_> {
    pub fn offers(&self, action: ShortcutAction) -> bool {
        let availability = self.application.availability_of(action, self.pane);
        !availability.is_hidden()
    }

    pub fn row_of(&self, action: ShortcutAction) -> ActionRow {
        let name = ActionName {
            usual: usual_name_of(action),
            action,
        };
        ActionRow {
            action,
            name: self.application.shown_name(name, self.pane),
        }
    }
}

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
        | ShortcutAction::SplitRightHere
        | ShortcutAction::SplitDownHere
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
        | ShortcutAction::ProjectCommands
        | ShortcutAction::ScrollToBottom => ActionPlace::OnlyInASearch,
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

const fn usual_name_of(action: ShortcutAction) -> &'static str {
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
        ShortcutAction::SplitRightHere | ShortcutAction::SplitDownHere => "local",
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
        ShortcutAction::ScrollToBottom => "jump latest end",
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
    if action == ShortcutAction::ScrollToBottom {
        return control_icon(ControlIcon::Chevron)
            .with_transformation(Transformation::rotate(percentage(QUARTER_TURN)));
    }
    control_icon(control_icon_of(action))
}

const fn control_icon_of(action: ShortcutAction) -> ControlIcon {
    match action {
        ShortcutAction::SplitRight | ShortcutAction::SplitRightHere => ControlIcon::SplitRight,
        ShortcutAction::SplitDown | ShortcutAction::SplitDownHere => ControlIcon::SplitDown,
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
