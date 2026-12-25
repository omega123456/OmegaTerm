use gpui::{
    AnyElement, Context, Div, InteractiveElement as _, IntoElement as _, KeyDownEvent,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _,
};
use gpui_component::checkbox::Checkbox;
use omegaterm_engine::command_line::prompt::WrittenPrompt;
use omegaterm_engine::contract::prompt::{PromptPart, PromptPartShown};
use omegaterm_engine::contract::settings::{SettingChange, SettingsRequest};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::icons::{ControlIcon, control_icon};
use crate::settings_panel::resetting::{
    ResetLook, go_to_control_before, reset_button, space_for_reset,
};
use crate::settings_panel::setting_texts::{part_label, part_with_new_values};
use crate::tab_bar::dragging::{DraggedPart, DropEdge, marked_on_edge, preview_named};
use crate::window::controls::{
    CheckboxName, SMALL_TEXT_SIZE, SMALL_TOOL_SIZE, ToolName, checkbox, in_text_colour,
    quiet_checkbox, switched_off_checkbox, tool_frame,
};

use super::PromptPage;

const ROW_HEIGHT: f32 = 32.0;
const GAP: f32 = 4.0;
const SAMPLE_GAP: f32 = 8.0;
const CORNER: f32 = 6.0;
const ICON_SIZE: f32 = 16.0;

pub(super) struct PartRows<'drawing, 'app> {
    pub page: &'drawing PromptPage,
    pub colours: WindowColours,
    pub is_usable: bool,
    pub cx: &'drawing Context<'app, PromptPage>,
}

struct PartMove {
    part: PromptPart,
    new_place: usize,
}

struct PressedOnGrip<'event> {
    part: PromptPart,
    key: &'event str,
}

impl PromptPage {
    fn move_part(&self, change: &PartMove, cx: &Context<Self>) {
        let order = &self.prompt(cx).parts;
        let new_order = order.with_part_at(change.part, change.new_place);
        if new_order != *order {
            self.change(SettingChange::PromptParts(new_order), cx);
        }
    }

    fn move_with_key(&self, pressed: &PressedOnGrip<'_>, cx: &mut Context<Self>) {
        let place = self.prompt(cx).parts.place_of(pressed.part);
        let new_place = match pressed.key {
            "up" => place.saturating_sub(1),
            "down" => place + 1,
            _ => return,
        };
        let change = PartMove {
            part: pressed.part,
            new_place,
        };
        cx.stop_propagation();
        self.move_part(&change, cx);
    }
}

impl PartRows<'_, '_> {
    pub fn drawn(&self) -> Div {
        let order = self.page.prompt(self.cx).parts.parts();
        let rows = order.iter().map(|part| {
            let is_open = self.is_usable && self.page.open_colours == Some(*part);
            div()
                .child(self.row(*part))
                .children(is_open.then(|| self.colour_choice(*part)))
        });
        div().children(rows)
    }

    fn row(&self, part: PromptPart) -> AnyElement {
        let row = div()
            .id(SharedString::from(format!("part-{part}")))
            .debug_selector(move || format!("part-{part}"))
            .flex()
            .items_center()
            .gap(sized(GAP))
            .h(sized(ROW_HEIGHT))
            .rounded(sized(CORNER))
            .child(self.grip(part))
            .child(self.name(part))
            .child(self.colour_button(part))
            .child(space_for_reset(self.reset_button_of(part)));
        if !self.is_usable {
            return row.into_any_element();
        }
        let order = self.page.prompt(self.cx).parts.clone();
        let place = order.place_of(part);
        let colours = self.colours;
        row.drag_over::<DraggedPart>(move |style, dragged, _, _| {
            let edge = match order.place_of(dragged.0) < place {
                true => DropEdge::Bottom,
                false => DropEdge::Top,
            };
            marked_on_edge(edge, style, &colours)
        })
        .on_drop(self.cx.listener(move |page, dragged: &DraggedPart, _, cx| {
            let change = PartMove {
                part: dragged.0,
                new_place: place,
            };
            page.move_part(&change, cx);
        }))
        .into_any_element()
    }

    fn grip(&self, part: PromptPart) -> AnyElement {
        let icon = in_text_colour(control_icon(ControlIcon::Grip).size(sized(ICON_SIZE)));
        if !self.is_usable {
            return div()
                .flex()
                .items_center()
                .justify_center()
                .size(sized(SMALL_TOOL_SIZE))
                .text_color(self.colours.quiet)
                .child(icon)
                .into_any_element();
        }
        let label = part_label(part);
        let name = ToolName {
            id: SharedString::from(format!("move-{part}")).into(),
            label: format!("Move {label}").into(),
        };
        tool_frame(name, &self.colours)
            .size(sized(SMALL_TOOL_SIZE))
            .when_some(self.page.part_focus.get(&part), |grip, focus| {
                grip.track_focus(&focus.grip)
            })
            .aria_description("Drag it, or press the up and down arrows.")
            .cursor_grab()
            .on_drag(DraggedPart(part), preview_named(label.into(), self.colours))
            .on_key_down(self.cx.listener(move |page, event: &KeyDownEvent, _, cx| {
                let key = event.keystroke.key.as_str();
                page.move_with_key(&PressedOnGrip { part, key }, cx);
            }))
            .child(icon)
            .into_any_element()
    }

    fn name(&self, part: PromptPart) -> Div {
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(sized(SAMPLE_GAP))
            .child(self.checkbox(part))
            .children(self.sample(part))
    }

    fn checkbox(&self, part: PromptPart) -> Checkbox {
        let name = CheckboxName {
            id: checkbox_id(part),
            label: part_label(part),
        };
        let is_shown = self.page.prompt(self.cx).shows(part);
        if !self.is_usable {
            return switched_off_checkbox(name, is_shown);
        }
        let checkbox = match is_shown {
            true => checkbox(name, is_shown, &self.colours),
            false => quiet_checkbox(name, is_shown, &self.colours),
        };
        checkbox.on_click(self.cx.listener(move |page, is_shown: &bool, _, cx| {
            let change = PromptPartShown {
                part,
                is_shown: *is_shown,
            };
            page.change(SettingChange::PromptPartShown(change), cx);
        }))
    }

    fn sample(&self, part: PromptPart) -> Option<Div> {
        let font = &self.page.application.read(self.cx).settings().look;
        let sample = div()
            .truncate()
            .font_family(font.font_family.clone())
            .text_size(sized(SMALL_TEXT_SIZE))
            .text_color(self.colours.quiet)
            .child(WrittenPrompt::sample_of(part)?);
        Some(sample)
    }

    fn reset_button_of(&self, part: PromptPart) -> Option<AnyElement> {
        let settings = self.page.application.read(self.cx).settings();
        let changes = settings.changes_to_default_part(part);
        let can_be_reset = self.is_usable && !changes.is_empty();
        if !can_be_reset {
            return None;
        }
        let look = ResetLook {
            id: format!("reset-part-{part}"),
            label: format!("Reset {}", part_with_new_values(part, &changes)),
        };
        let button = reset_button(look, &self.colours).on_click(self.cx.listener(
            move |page, event, window, cx| {
                page.request(SettingsRequest::ChangeInOneStep(changes.clone()), cx);
                go_to_control_before(event, window, cx);
            },
        ));
        Some(button.into_any_element())
    }
}

const fn checkbox_id(part: PromptPart) -> &'static str {
    match part {
        PromptPart::Username => "show-username",
        PromptPart::Folder => "show-folder",
        PromptPart::Branch => "show-branch",
        PromptPart::Changes => "show-changes",
        PromptPart::Exit => "show-exit",
        PromptPart::Time => "show-time",
        PromptPart::Clock => "show-clock",
    }
}
