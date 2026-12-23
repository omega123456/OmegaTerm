use gpui_component::menu::PopupMenuItem;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::workspace::split_tree::{Edge, Neighbour};

use crate::actions::run_shortcut;

use super::menu_parts::{ItemText, MenuParts};

pub fn items(pane: PaneId, parts: &MenuParts<'_>) -> Vec<PopupMenuItem> {
    let Some(tab) = parts.state.workspace().tab_holding(pane) else {
        return Vec::new();
    };
    let is_alone = !tab.splits.has_several_panes();
    let has_room = |edge| parts.state.has_room_beside(Neighbour { pane, edge });
    let is_too_narrow = !has_room(Edge::Right);
    let is_too_low = !has_room(Edge::Bottom);
    let has_no_room = is_too_narrow && is_too_low;
    let item = |label, action| shortcut_item(label, action, &PaneParts { pane, parts });
    vec![
        item("Copy", ShortcutAction::Copy),
        item("Paste", ShortcutAction::Paste),
        item("Find", ShortcutAction::Find),
        PopupMenuItem::separator(),
        item("Split right", ShortcutAction::SplitRight).disabled(is_too_narrow),
        item("Split down", ShortcutAction::SplitDown).disabled(is_too_low),
        item("Duplicate", ShortcutAction::DuplicatePane).disabled(has_no_room),
        item("Zoom", ShortcutAction::Zoom).disabled(is_alone),
        item("Make all panes equal", ShortcutAction::EqualPanes).disabled(is_alone),
        PopupMenuItem::separator(),
        parts
            .item(
                ItemText::plain("Move to its own tab"),
                move |application, cx| application.move_pane_to_own_tab(pane, cx),
            )
            .disabled(is_alone),
        item("Close pane", ShortcutAction::ClosePane),
    ]
}

struct PaneParts<'parts, 'state> {
    pane: PaneId,
    parts: &'parts MenuParts<'state>,
}

fn shortcut_item(
    label: &'static str,
    action: ShortcutAction,
    of_pane: &PaneParts<'_, '_>,
) -> PopupMenuItem {
    let PaneParts { pane, parts } = *of_pane;
    parts.item(parts.with_keys(label, action), move |application, cx| {
        application.focus_pane(pane, cx);
        run_shortcut(application, action, cx);
    })
}
