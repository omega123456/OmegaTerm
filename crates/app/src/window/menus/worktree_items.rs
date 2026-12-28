use gpui::{Context, SharedString};
use gpui_component::menu::PopupMenuItem;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::Tab;
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::workspace::split_tree::Edge;

use crate::application::state::Application;
use crate::application::worktrees::making::{WorktreeSource, WorktreeSpot};

use super::menu_parts::{ActionOfPane, ItemText, MenuParts};

pub fn new_worktree_item(pane: Option<PaneId>, parts: &MenuParts<'_>) -> PopupMenuItem {
    let action = ShortcutAction::NewWorktree;
    let reason = parts.state.availability_of(action, pane).reason();
    let text = parts.action_text(action);
    let note = reason.map(SharedString::from).or(text.note);
    let label = text.label;
    let want_worktree = move |application: &mut Application, cx: &mut Context<Application>| {
        if let Some(pane) = pane {
            let spot = WorktreeSpot::Tab;
            application.want_worktree(WorktreeSource { pane, spot }, cx);
        }
    };
    parts
        .item(ItemText { label, note }, want_worktree)
        .disabled(reason.is_some())
}

pub fn worktree_split_items(pane: PaneId, parts: &MenuParts<'_>) -> [PopupMenuItem; 2] {
    let split = |action, edge| {
        let wanted = ActionOfPane {
            action,
            pane: Some(pane),
        };
        let source = WorktreeSource {
            pane,
            spot: WorktreeSpot::Beside(edge),
        };
        parts.action_item(wanted, move |application, cx| {
            application.want_worktree(source, cx);
        })
    };
    [
        split(ShortcutAction::SplitRightInWorktree, Edge::Right),
        split(ShortcutAction::SplitDownInWorktree, Edge::Bottom),
    ]
}

pub fn clean_up_item(parts: &MenuParts<'_>) -> PopupMenuItem {
    let wanted = ActionOfPane {
        action: ShortcutAction::CleanUpWorktrees,
        pane: None,
    };
    parts.action_item(wanted, Application::want_worktree_list)
}

pub fn close_pane_and_remove_item(pane: PaneId, parts: &MenuParts<'_>) -> Option<PopupMenuItem> {
    let action = ShortcutAction::ClosePaneAndRemoveWorktree;
    let availability = parts.state.availability_of(action, Some(pane));
    let is_shown = !availability.is_hidden();
    is_shown.then(|| removing_item(parts.action_text(action), pane, parts))
}

pub fn close_tab_and_remove_item(tab: &Tab, parts: &MenuParts<'_>) -> Option<PopupMenuItem> {
    let is_in_one_worktree = parts.state.is_tab_in_one_worktree(tab.id);
    let text = ItemText::plain("Close and remove worktree");
    is_in_one_worktree.then(|| removing_item(text, tab.focused_pane, parts))
}

fn removing_item(text: ItemText, pane: PaneId, parts: &MenuParts<'_>) -> PopupMenuItem {
    let shell_worktree = parts
        .state
        .pane(pane)
        .and_then(|state| state.shell_worktree_beside_agent());
    let shell_note = shell_worktree.map(|name| format!("Shell worktree: {name}").into());
    let label = text.label;
    let note = shell_note.or(text.note);
    parts.item(ItemText { label, note }, move |application, _| {
        application.want_worktree_removed(pane);
    })
}
