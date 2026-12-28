use gpui_component::menu::PopupMenuItem;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::workspace::split_tree::{Edge, Neighbour};

use crate::actions::{PaneShortcut, run_in_pane};

use super::menu_parts::{ActionOfPane, MenuParts};
use super::worktree_items::{close_pane_and_remove_item, worktree_split_items};

pub fn items(pane: PaneId, parts: &MenuParts<'_>) -> Vec<PopupMenuItem> {
    let Some(tab) = parts.state.workspace().tab_holding(pane) else {
        return Vec::new();
    };
    let is_alone = !tab.splits.has_several_panes();
    let has_room = |edge| parts.state.has_room_beside(Neighbour { pane, edge });
    let is_too_narrow = !has_room(Edge::Right);
    let is_too_low = !has_room(Edge::Bottom);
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
        item("Split right", ShortcutAction::SplitRight).disabled(is_too_narrow),
        item("Split down", ShortcutAction::SplitDown).disabled(is_too_low),
        worktree_right,
        worktree_below,
        item("Zoom", ShortcutAction::Zoom).disabled(is_alone),
        item("Make all panes equal", ShortcutAction::EqualPanes).disabled(is_alone),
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
    parts.item(
        parts.with_keys(label, wanted.action),
        move |application, cx| run_in_pane(application, wanted, cx),
    )
}
