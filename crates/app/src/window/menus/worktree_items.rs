use gpui_component::menu::PopupMenuItem;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::Tab;
use omegaterm_engine::workspace::split_tree::{Edge, Neighbour};

use crate::application::worktrees::making::{WorktreeSource, WorktreeSpot};

use super::menu_parts::{ItemText, MenuParts};

const REASON: &str = "Needs a local git repository";

pub fn new_worktree_item(pane: Option<PaneId>, parts: &MenuParts<'_>) -> PopupMenuItem {
    let pane = pane.filter(|pane| parts.state.repository_of(*pane).is_some());
    let Some(pane) = pane else {
        return parts
            .item(
                ItemText {
                    label: "New worktree".into(),
                    note: Some(REASON.into()),
                },
                |_, _| {},
            )
            .disabled(true);
    };
    let source = WorktreeSource {
        pane,
        spot: WorktreeSpot::Tab,
    };
    parts.item(ItemText::plain("New worktree"), move |application, cx| {
        application.want_worktree(source, cx);
    })
}

pub fn worktree_split_items(pane: PaneId, parts: &MenuParts<'_>) -> [PopupMenuItem; 2] {
    let is_in_repository = parts.state.repository_of(pane).is_some();
    let split = |label: &'static str, edge| {
        let source = WorktreeSource {
            pane,
            spot: WorktreeSpot::Beside(edge),
        };
        let has_room = parts.state.has_room_beside(Neighbour { pane, edge });
        let can_be_used = is_in_repository && has_room;
        parts
            .item(ItemText::plain(label), move |application, cx| {
                application.want_worktree(source, cx);
            })
            .disabled(!can_be_used)
    };
    [
        split("Split right in a new worktree", Edge::Right),
        split("Split down in a new worktree", Edge::Bottom),
    ]
}

pub fn clean_up_item(parts: &MenuParts<'_>) -> PopupMenuItem {
    parts
        .item(ItemText::plain("Clean up worktrees"), |application, cx| {
            application.want_worktree_list(cx);
        })
        .disabled(!parts.state.has_worktree_projects())
}

pub fn close_pane_and_remove_item(pane: PaneId, parts: &MenuParts<'_>) -> Option<PopupMenuItem> {
    let is_in_worktree = parts.state.is_in_worktree(pane);
    is_in_worktree.then(|| removing_item("Close pane and remove worktree", pane, parts))
}

pub fn close_tab_and_remove_item(tab: &Tab, parts: &MenuParts<'_>) -> Option<PopupMenuItem> {
    let is_in_one_worktree = parts.state.is_tab_in_one_worktree(tab.id);
    is_in_one_worktree.then(|| removing_item("Close and remove worktree", tab.focused_pane, parts))
}

fn removing_item(label: &'static str, pane: PaneId, parts: &MenuParts<'_>) -> PopupMenuItem {
    let shell_worktree = parts
        .state
        .pane(pane)
        .and_then(|state| state.shell_worktree_beside_agent());
    let text = ItemText {
        label: label.into(),
        note: shell_worktree.map(|name| format!("Shell worktree: {name}").into()),
    };
    parts.item(text, move |application, _| {
        application.want_worktree_removed(pane);
    })
}
