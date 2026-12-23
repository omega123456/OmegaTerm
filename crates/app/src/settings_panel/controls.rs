use gpui::{
    App, ClickEvent, Div, ElementId, FontWeight, InteractiveElement as _, ParentElement as _, Role,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, relative,
};
use gpui_component::checkbox::Checkbox;
use gpui_component::tooltip::Tooltip;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::window::controls::{FocusOutline as _, SMALL_TEXT_SIZE, text_button};
use crate::window::revealing::ScrollsIntoView as _;

const HEADING_TOP: f32 = 16.0;
const SMALL_GAP: f32 = 8.0;
const WIDE_BUTTON_HEIGHT: f32 = 32.0;
const SEGMENT_HEIGHT: f32 = 28.0;
const SEGMENT_GAP: f32 = 2.0;
const SEGMENT_PADDING: f32 = 4.0;
const SEGMENTED_CORNER: f32 = 8.0;
const CORNER: f32 = 6.0;
const UNDERLINED_SIDE_PADDING: f32 = 8.0;
const UNDERLINED_PADDING: f32 = 4.0;
const SWITCHED_OFF_OPACITY: f32 = 0.5;
const HINT_LINE_HEIGHT: f32 = 1.35;

pub struct Choice<Value> {
    pub label: &'static str,
    pub is_chosen: bool,
    pub value: Value,
}

pub struct SegmentedLook<'look> {
    pub name: &'static str,
    pub colours: &'look WindowColours,
}

pub fn heading(text: impl Into<SharedString>) -> Div {
    div()
        .mt(sized(HEADING_TOP))
        .mb(sized(SMALL_GAP))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

pub fn hint(text: impl Into<SharedString>, colours: &WindowColours) -> Div {
    div()
        .mb(sized(SMALL_GAP))
        .text_size(sized(SMALL_TEXT_SIZE))
        .line_height(relative(HINT_LINE_HEIGHT))
        .text_color(colours.quiet)
        .child(text.into())
}

pub struct Explanation {
    pub id: ElementId,
    pub text: SharedString,
    pub is_refusal: bool,
}

pub fn explanation(shown: Explanation, colours: &WindowColours) -> Stateful<Div> {
    hint(shown.text.clone(), colours)
        .id(shown.id)
        .role(Role::Status)
        .aria_label(shown.text)
        .when(shown.is_refusal, |explanation| {
            explanation.text_color(colours.statuses.needs_you)
        })
}

pub fn wide_button(
    id: &'static str,
    label: impl Into<SharedString>,
    colours: &WindowColours,
) -> Stateful<Div> {
    text_button(id, label, colours)
        .w_full()
        .my(sized(SMALL_GAP))
        .min_h(sized(WIDE_BUTTON_HEIGHT))
        .font_weight(FontWeight::NORMAL)
}

pub fn underlined_button(
    id: &'static str,
    label: &'static str,
    colours: &WindowColours,
) -> Stateful<Div> {
    let ink = colours.ink;
    div()
        .id(id)
        .debug_selector(move || id.into())
        .focusable()
        .tab_stop(true)
        .role(Role::Button)
        .aria_label(label)
        .px(sized(UNDERLINED_SIDE_PADDING))
        .py(sized(UNDERLINED_PADDING))
        .rounded(sized(CORNER))
        .underline()
        .text_color(colours.quiet)
        .hover(move |style| style.text_color(ink))
        .focus_outline(colours)
        .scrolls_into_view()
        .child(label)
}

pub fn switched_off(button: Stateful<Div>, reason: &'static str) -> Stateful<Div> {
    button
        .text_decoration_none()
        .opacity(SWITCHED_OFF_OPACITY)
        .tooltip(move |window, cx| Tooltip::new(reason).build(window, cx))
}

pub fn checkbox(id: &'static str, label: &'static str, is_checked: bool) -> Checkbox {
    Checkbox::new(id)
        .label(label)
        .checked(is_checked)
        .text_size(sized(SMALL_TEXT_SIZE))
        .debug_selector(move || id.into())
}

pub fn segmented<Value, Handler>(
    look: &SegmentedLook<'_>,
    choices: impl IntoIterator<Item = Choice<Value>>,
    on_choose: impl Fn(Value) -> Handler,
) -> Stateful<Div>
where
    Handler: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    let segments = choices.into_iter().map(|choice| {
        let handler = on_choose(choice.value);
        segment(choice.label, choice.is_chosen, look).on_click(handler)
    });
    div()
        .id(look.name)
        .role(Role::RadioGroup)
        .aria_label(look.name)
        .flex()
        .gap(sized(SEGMENT_GAP))
        .p(sized(SEGMENT_GAP))
        .mb(sized(SMALL_GAP))
        .rounded(sized(SEGMENTED_CORNER))
        .bg(look.colours.hover)
        .children(segments.collect::<Vec<_>>())
}

fn segment(label: &'static str, is_chosen: bool, look: &SegmentedLook<'_>) -> Stateful<Div> {
    let colours = look.colours;
    let selector = format!("{}: {label}", look.name);
    div()
        .id(label)
        .debug_selector(move || selector)
        .focusable()
        .tab_stop(true)
        .role(Role::RadioButton)
        .aria_label(label)
        .aria_selected(is_chosen)
        .flex()
        .flex_1()
        .items_center()
        .justify_center()
        .min_h(sized(SEGMENT_HEIGHT))
        .px(sized(SEGMENT_PADDING))
        .rounded(sized(CORNER))
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
        .cursor_pointer()
        .when(is_chosen, |segment| {
            segment
                .bg(colours.raised)
                .text_color(colours.ink)
                .font_weight(FontWeight::SEMIBOLD)
        })
        .focus_outline(colours)
        .scrolls_into_view()
        .child(label)
}

pub fn question_frame(
    id: &'static str,
    spoken: impl Into<SharedString>,
    colours: &WindowColours,
) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.into())
        .role(Role::Alert)
        .aria_label(spoken)
        .flex()
        .flex_col()
        .gap(sized(SMALL_GAP))
        .mb(sized(SMALL_GAP))
        .p(sized(SMALL_GAP))
        .rounded(sized(CORNER))
        .border_1()
        .border_color(colours.statuses.needs_you)
        .text_size(sized(SMALL_TEXT_SIZE))
}

pub fn choices_of<Value: Copy + PartialEq + 'static>(
    all: &'static [Value],
    chosen: Value,
    label_of: fn(Value) -> &'static str,
) -> impl Iterator<Item = Choice<Value>> {
    all.iter().map(move |value| Choice {
        label: label_of(*value),
        is_chosen: *value == chosen,
        value: *value,
    })
}
