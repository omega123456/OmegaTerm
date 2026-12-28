use gpui_component::menu::PopupMenuItem;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::actions::{PaneShortcut, run_in_pane};

use super::menu_parts::{ActionOfPane, MenuParts};
use super::worktree_items::{close_pane_and_remove_item, worktree_split_items};

pub fn items(pane: PaneId, parts: &MenuParts<'_>) -> Vec<PopupMenuItem> {
    if parts.state.workspace().tab_holding(pane).is_none() {
        return Vec::new();
    }
    let item = |label, action| shortcut_item(label, PaneShortcut { pane, action }, parts);
    let to_own_tab = ActionOfPane {
        action: ShortcutAction::MovePaneToOwnTab,
        pane: Some(pane),
    };
    let [worktree_right, worktree_below] = worktree_split_items(pane, parts);
    let items = [
        item("Copy", ShortcutAction::Copy),
        item("Paste", ShortcutAction::Paste),
        item("Find", ShortcutAction::Find),
        PopupMenuItem::separator(),
        item("Project commands…", ShortcutAction::ProjectCommands),
        PopupMenuItem::separator(),
        item("Split right", ShortcutAction::SplitRight),
        item("Split down", ShortcutAction::SplitDown),
        worktree_right,
        worktree_below,
        item("Zoom", ShortcutAction::Zoom),
        item("Make all panes equal", ShortcutAction::EqualPanes),
        PopupMenuItem::separator(),
        parts.action_item(to_own_tab, move |application, cx| {
            application.move_pane_to_own_tab(pane, cx);
        }),
        item("Close pane", ShortcutAction::ClosePane),
    ];
    let removing = close_pane_and_remove_item(pane, parts);
    items.into_iter().chain(removing).collect()
}

fn shortcut_item(
    label: &'static str,
    wanted: PaneShortcut,
    parts: &MenuParts<'_>,
) -> PopupMenuItem {
    let availability = parts
        .state
        .availability_of(wanted.action, Some(wanted.pane));
    parts
        .item(
            parts.with_keys(label, wanted.action),
            move |application, cx| run_in_pane(application, wanted, cx),
        )
        .disabled(!availability.is_available())
}
