use gpui::{
    App, BoxShadow, Div, ElementId, Entity, FontWeight, InteractiveElement, IntoElement,
    MouseButton, ParentElement as _, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Svg, Transformation, Window, div, percentage, point,
    prelude::FluentBuilder as _, px,
};
use gpui_component::button::Button;
use gpui_component::checkbox::Checkbox;
use gpui_component::input::{Input, InputState};
use gpui_component::tooltip::Tooltip;
use gpui_component::{Disableable as _, Sizable as _};

use crate::app_zoom::sized;
use crate::appearance::{FilledColours, WindowColours};
use crate::icons::{ControlIcon, control_icon};

use super::click_look::{ClickLook, ReactsToClicks as _};
use super::revealing::ScrollsIntoView as _;

pub const TOOL_SIZE: f32 = 28.0;
pub const SMALL_TOOL_SIZE: f32 = 24.0;
pub const SMALL_TEXT_SIZE: f32 = 12.0;
const BUTTON_TEXT_SIZE: f32 = 13.0;
const FILTER_HEIGHT: f32 = 28.0;
const FILTER_PADDING: f32 = 8.0;
const TOOL_PADDING: f32 = 4.0;
const CORNER: f32 = 6.0;
const CHEVRON_SIZE: f32 = 12.0;
const QUARTER_TURN: f32 = 0.25;
const FOCUS_OUTLINE_WIDTH: f32 = 2.0;
const TEXT_BUTTON_HEIGHT: f32 = 28.0;
const TEXT_BUTTON_PADDING: f32 = 10.0;
const PILL_BUTTON_HEIGHT: f32 = 24.0;
pub const ROOM_AROUND_CHECKBOX: f32 = 4.0;

pub fn focus_outline(colours: &WindowColours) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: colours.accent,
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(FOCUS_OUTLINE_WIDTH),
        inset: true,
    }]
}

pub struct FilterLook<'look> {
    pub label: &'static str,
    pub colours: &'look WindowColours,
    pub is_focused: bool,
}

pub fn filter_field(state: &Entity<InputState>, look: FilterLook<'_>) -> Div {
    div()
        .min_w_0()
        .h(sized(FILTER_HEIGHT))
        .rounded(sized(CORNER))
        .border_1()
        .border_color(look.colours.line)
        .when(look.is_focused, |field| {
            field.shadow(focus_outline(look.colours))
        })
        .child(
            Input::new(state)
                .aria_label(look.label)
                .appearance(false)
                .h_full()
                .px(sized(FILTER_PADDING))
                .small()
                .text_size(sized(BUTTON_TEXT_SIZE)),
        )
}

pub trait FocusOutline: StatefulInteractiveElement + Styled + Sized {
    fn focus_outline(self, colours: &WindowColours) -> Self {
        let outline = focus_outline(colours);
        self.focus_visible(|style| style.shadow(outline))
    }
}

impl<Control: StatefulInteractiveElement + Styled + Sized> FocusOutline for Control {}

pub trait KeepsPressFromRow: InteractiveElement {
    fn keeps_press_from_row(self) -> Self {
        self.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    }
}

impl KeepsPressFromRow for Stateful<Div> {}

pub struct ToolLook {
    pub id: ElementId,
    pub icon: ControlIcon,
    pub label: SharedString,
}

pub struct ToolName {
    pub id: ElementId,
    pub label: SharedString,
}

pub fn tool_button(look: ToolLook, colours: &WindowColours) -> Stateful<Div> {
    let name = ToolName {
        id: look.id,
        label: look.label,
    };
    let icon = control_icon(look.icon).size_full();
    tool_frame(name, colours).child(in_text_colour(icon))
}

pub fn tool_frame(name: ToolName, colours: &WindowColours) -> Stateful<Div> {
    let colours = *colours;
    let tooltip = name.label.clone();
    let selector = name.id.to_string();
    div()
        .id(name.id)
        .debug_selector(move || selector)
        .focusable()
        .tab_stop(true)
        .role(Role::Button)
        .aria_label(name.label)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(sized(TOOL_SIZE))
        .p(sized(TOOL_PADDING))
        .rounded(sized(CORNER))
        .text_color(colours.quiet)
        .reacts_to_clicks(ClickLook::button_without_border(&colours))
        .focus_outline(&colours)
        .scrolls_into_view()
        .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
}

pub fn in_text_colour(drawing: Svg) -> impl IntoElement {
    ColouredLikeText { drawing }
}

pub fn chevron(points_down: bool) -> impl IntoElement {
    let arrow = control_icon(ControlIcon::Chevron)
        .flex_none()
        .size(sized(CHEVRON_SIZE));
    if points_down {
        return in_text_colour(
            arrow.with_transformation(Transformation::rotate(percentage(QUARTER_TURN))),
        );
    }
    in_text_colour(arrow)
}

#[derive(IntoElement)]
struct ColouredLikeText {
    drawing: Svg,
}

impl RenderOnce for ColouredLikeText {
    fn render(self, window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let colour = window.text_style().color;
        self.drawing.text_color(colour)
    }
}

pub fn text_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    colours: &WindowColours,
) -> Stateful<Div> {
    resting_button(id, label, colours).reacts_to_clicks(ClickLook::button(colours))
}

pub fn main_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    colours: &WindowColours,
) -> Stateful<Div> {
    filled_with(&colours.controls.main, resting_button(id, label, colours))
}

pub fn dangerous_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    colours: &WindowColours,
) -> Stateful<Div> {
    filled_with(
        &colours.controls.dangerous,
        resting_button(id, label, colours),
    )
}

pub fn switched_off_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    colours: &WindowColours,
) -> Button {
    let label = label.into();
    let id = id.into();
    let selector = id.to_string();
    let shown_label = div()
        .text_size(sized(BUTTON_TEXT_SIZE))
        .child(label.clone());
    Button::new(id)
        .debug_selector(move || selector)
        .accessibility_label(label)
        .child(shown_label)
        .disabled(true)
        .outline()
        .min_h(sized(TEXT_BUTTON_HEIGHT))
        .px(sized(TEXT_BUTTON_PADDING))
        .border_color(colours.line)
        .bg(colours.raised)
        .text_color(colours.quiet)
        .font_weight(FontWeight::SEMIBOLD)
}

pub fn pill_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    colours: &WindowColours,
) -> Stateful<Div> {
    text_button(id, label, colours)
        .min_h(sized(PILL_BUTTON_HEIGHT))
        .rounded_full()
        .border_color(colours.floating.edge)
}

fn filled_with(fill: &FilledColours, button: Stateful<Div>) -> Stateful<Div> {
    button
        .bg(fill.resting)
        .text_color(fill.label)
        .border_color(fill.resting)
        .reacts_to_clicks(ClickLook::filled_button(fill))
}

fn resting_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    colours: &WindowColours,
) -> Stateful<Div> {
    let label = label.into();
    let id = id.into();
    let selector = id.to_string();
    div()
        .id(id)
        .debug_selector(move || selector)
        .focusable()
        .tab_stop(true)
        .role(Role::Button)
        .aria_label(label.clone())
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .min_h(sized(TEXT_BUTTON_HEIGHT))
        .px(sized(TEXT_BUTTON_PADDING))
        .rounded(sized(CORNER))
        .border_1()
        .border_color(colours.line)
        .font_weight(FontWeight::SEMIBOLD)
        .focus_outline(colours)
        .scrolls_into_view()
        .child(label)
}

pub struct CheckboxName<Label = &'static str> {
    pub id: &'static str,
    pub label: Label,
}

pub fn checkbox(
    name: CheckboxName<impl Into<SharedString>>,
    is_checked: bool,
    colours: &WindowColours,
) -> Checkbox {
    resting_checkbox(name, is_checked).reacts_to_clicks(ClickLook::button_without_border(colours))
}

pub fn switched_off_checkbox(name: CheckboxName, is_checked: bool) -> Checkbox {
    resting_checkbox(name, is_checked).disabled(true)
}

fn resting_checkbox(name: CheckboxName<impl Into<SharedString>>, is_checked: bool) -> Checkbox {
    let label = name.label.into();
    checkbox_without_label(name.id, is_checked).label(label)
}

pub fn quiet_checkbox(name: CheckboxName, is_checked: bool, colours: &WindowColours) -> Checkbox {
    checkbox_without_label(name.id, is_checked)
        .reacts_to_clicks(ClickLook::button_without_border(colours))
        .accessibility_label(name.label)
        .child(div().text_color(colours.quiet).child(name.label))
}

pub fn checkbox_in_row(name: ToolName, is_checked: bool, colours: &WindowColours) -> Checkbox {
    checkbox_without_label(name.id, is_checked)
        .reacts_to_clicks(ClickLook::button_without_border(colours))
        .accessibility_label(name.label)
}

fn checkbox_without_label(id: impl Into<ElementId>, is_checked: bool) -> Checkbox {
    let id = id.into();
    let selector = id.to_string();
    Checkbox::new(id)
        .debug_selector(move || selector)
        .checked(is_checked)
        .text_size(sized(SMALL_TEXT_SIZE))
        .p(sized(ROOM_AROUND_CHECKBOX))
        .m(sized(-ROOM_AROUND_CHECKBOX))
        .rounded(sized(CORNER))
}

pub fn layer_that_shows_clicks(name: impl Into<SharedString>, look: ClickLook) -> Stateful<Div> {
    let name = name.into();
    let selector = name.to_string();
    div()
        .id(name)
        .debug_selector(move || selector)
        .absolute()
        .inset_0()
        .rounded(sized(CORNER))
        .reacts_to_clicks(look)
}
