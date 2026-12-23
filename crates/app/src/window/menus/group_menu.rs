use gpui::{
    Div, InteractiveElement as _, ParentElement as _, Stateful, Styled as _, div,
    prelude::FluentBuilder as _,
};
use gpui_component::menu::PopupMenuItem;
use omegaterm_engine::contract::colours::Colour;
use omegaterm_engine::contract::identifiers::GroupId;
use omegaterm_engine::contract::layout::GROUP_COLOURS;
use omegaterm_engine::workspace::tabs::Step;

use crate::app_zoom::sized;
use crate::application::events::{ApplicationEvent, RenamedItem};

use super::menu_parts::{ChoiceName, ChoiceParts, ItemText, MenuParts, row_of_choices};

const SWATCH_SIZE: f32 = 22.0;
const CHOSEN_BORDER: f32 = 2.0;

pub fn items(group: GroupId, parts: &MenuParts<'_>) -> Vec<PopupMenuItem> {
    let Some(chosen_colour) = parts
        .state
        .workspace()
        .group(group)
        .map(|group| group.colour)
    else {
        return Vec::new();
    };
    let choices = parts.choices();
    let changing = vec![
        parts.item(ItemText::plain("Rename"), move |_, cx| {
            cx.emit(ApplicationEvent::RenamingWanted(RenamedItem::Group(group)));
        }),
        parts.item(ItemText::plain("Duplicate"), move |application, cx| {
            application.take_step_and_type(application.workspace().duplicate_group(group), cx);
        }),
        row_of_choices(move || colour_choices(group, chosen_colour, &choices)),
        parts.item(
            ItemText::plain("New tab in this group"),
            move |application, cx| {
                let workspace = application.workspace();
                let step = workspace.open_tab(workspace.default_shell(), Some(group));
                application.take_step_and_type(step, cx);
            },
        ),
        PopupMenuItem::separator(),
    ];
    changing
        .into_iter()
        .chain(ordering_items(group, parts))
        .collect()
}

fn ordering_items(group: GroupId, parts: &MenuParts<'_>) -> [PopupMenuItem; 3] {
    [
        parts.item(ItemText::plain("Move up"), move |application, cx| {
            let next = application.workspace().with_nudged_group(group, Step::Back);
            application.change_workspace(next, cx);
        }),
        parts.item(ItemText::plain("Move down"), move |application, cx| {
            let next = application
                .workspace()
                .with_nudged_group(group, Step::Forward);
            application.change_workspace(next, cx);
        }),
        parts.item(
            ItemText::plain("Remove the group, keep its tabs"),
            move |application, cx| {
                application.change_workspace(application.workspace().without_group(group), cx);
            },
        ),
    ]
}

fn colour_choices(group: GroupId, chosen: Colour, choices: &ChoiceParts) -> Vec<Stateful<Div>> {
    GROUP_COLOURS
        .into_iter()
        .zip(1..)
        .map(|(colour, number)| {
            let is_chosen = colour == chosen;
            let name = ChoiceName {
                label: format!("Colour {number}").into(),
                is_chosen,
            };
            choices
                .choice(name, move |application, cx| {
                    let next = application.workspace().with_group_colour(group, colour);
                    application.change_workspace(next, cx);
                })
                .rounded_full()
                .border(sized(CHOSEN_BORDER))
                .border_color(choices.colours.raised)
                .when(is_chosen, |choice| choice.border_color(choices.colours.ink))
                .child(
                    div()
                        .id("swatch")
                        .size(sized(SWATCH_SIZE))
                        .rounded_full()
                        .bg(choices.colours.group_mark(colour)),
                )
        })
        .collect()
}
