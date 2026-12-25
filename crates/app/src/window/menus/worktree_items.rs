use gpui_component::menu::PopupMenuItem;
use omegaterm_engine::contract::identifiers::PaneId;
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
