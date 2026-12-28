use gpui::{Div, ParentElement as _, Stateful, Styled as _, prelude::FluentBuilder as _};
use gpui_component::menu::PopupMenuItem;
use omegaterm_engine::contract::identifiers::TabId;
use omegaterm_engine::contract::layout::{Tab, TabIcon};
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::workspace::tabs::Step;

use crate::app_zoom::sized;
use crate::application::events::{ApplicationEvent, RenamedItem};
use crate::application::questions::ClosingTarget;
use crate::icons::tab_icon;

use super::menu_parts::{
    ActionOfPane, ChoiceName, ChoiceParts, ItemText, MenuParts, row_of_choices,
};
use super::worktree_items::{close_tab_and_remove_item, new_worktree_item, worktree_split_items};

const ICON_SIZE: f32 = 20.0;
const CORNER: f32 = 6.0;

pub fn items(tab: TabId, parts: &MenuParts<'_>) -> Vec<PopupMenuItem> {
    let Some(tab) = parts.state.workspace().tab(tab) else {
        return Vec::new();
    };
    [
        naming_items(tab, parts),
        vec![PopupMenuItem::separator()],
        worktree_items(tab, parts),
        vec![PopupMenuItem::separator()],
        grouping_items(tab, parts),
        vec![PopupMenuItem::separator()],
        ordering_items(tab.id, parts),
        close_tab_and_remove_item(tab, parts).into_iter().collect(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn worktree_items(tab: &Tab, parts: &MenuParts<'_>) -> Vec<PopupMenuItem> {
    let pane = tab.focused_pane;
    let new_tab = new_worktree_item(Some(pane), parts);
    if tab.splits.has_several_panes() {
        return vec![new_tab];
    }
    let [right, below] = worktree_split_items(pane, parts);
    vec![new_tab, right, below]
}

fn naming_items(tab: &Tab, parts: &MenuParts<'_>) -> Vec<PopupMenuItem> {
    let id = tab.id;
    let chosen_icon = tab.icon;
    let choices = parts.choices();
    vec![
        parts.item(
            parts.with_keys("Rename", ShortcutAction::RenameTab),
            move |_, cx| cx.emit(ApplicationEvent::RenamingWanted(RenamedItem::Tab(id))),
        ),
        parts.item(
            parts.with_keys("Duplicate", ShortcutAction::DuplicateTab),
            move |application, cx| {
                application.take_step_and_type(application.workspace().duplicate_tab(id), cx);
            },
        ),
        row_of_choices(move || icon_choices(id, chosen_icon, &choices)),
        parts.item(
            ItemText::plain("Pick the icon automatically"),
            move |application, cx| {
                application.change_workspace(application.workspace().with_tab_icon(id, None), cx);
            },
        ),
    ]
}

fn icon_choices(tab: TabId, chosen: Option<TabIcon>, choices: &ChoiceParts) -> Vec<Stateful<Div>> {
    let colours = choices.colours;
    TabIcon::ALL
        .iter()
        .copied()
        .map(|icon| {
            let is_chosen = chosen == Some(icon);
            let name = ChoiceName {
                label: format!("{icon} icon").into(),
                is_chosen,
            };
            choices
                .choice(name, move |application, cx| {
                    let next = application.workspace().with_tab_icon(tab, Some(icon));
                    application.change_workspace(next, cx);
                })
                .rounded(sized(CORNER))
                .when(is_chosen, |choice| choice.bg(colours.hover))
                .child(
                    tab_icon(icon)
                        .size(sized(ICON_SIZE))
                        .text_color(colours.quiet),
                )
        })
        .collect()
}

fn grouping_items(tab: &Tab, parts: &MenuParts<'_>) -> Vec<PopupMenuItem> {
    let id = tab.id;
    let groups = &parts.state.workspace().layout().groups;
    let other_groups = groups
        .iter()
        .filter(|group| tab.group != Some(group.id))
        .map(|group| {
            let target = group.id;
            let text = ItemText::plain(format!("Move to {}", group.name));
            parts.item(text, move |application, cx| {
                let next = application.workspace().with_tab_in_group(id, Some(target));
                application.change_workspace(next, cx);
            })
        });
    let to_new_group = ActionOfPane {
        action: ShortcutAction::MoveTabToNewGroup,
        pane: Some(tab.focused_pane),
    };
    let new_group = parts.action_item(to_new_group, move |application, cx| {
        application.change_workspace(application.workspace().with_tab_in_new_group(id), cx);
    });
    let leaving = tab.group.map(|_| {
        parts.item(
            ItemText::plain("Take out of the group"),
            move |application, cx| {
                let next = application.workspace().with_tab_in_group(id, None);
                application.change_workspace(next, cx);
            },
        )
    });
    other_groups.chain([new_group]).chain(leaving).collect()
}

fn ordering_items(tab: TabId, parts: &MenuParts<'_>) -> Vec<PopupMenuItem> {
    vec![
        parts.item(ItemText::plain("Move up"), move |application, cx| {
            let next = application.workspace().with_nudged_tab(tab, Step::Back);
            application.change_workspace(next, cx);
        }),
        parts.item(ItemText::plain("Move down"), move |application, cx| {
            let next = application.workspace().with_nudged_tab(tab, Step::Forward);
            application.change_workspace(next, cx);
        }),
        parts.item(
            parts.with_keys("Close tab", ShortcutAction::CloseTab),
            move |application, cx| application.close_when_agreed(ClosingTarget::Tab(tab), cx),
        ),
    ]
}
