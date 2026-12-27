use gpui::{
    App, ClickEvent, Div, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Role, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _,
    Window, div, prelude::FluentBuilder as _, relative, transparent_black,
};
use gpui_component::tooltip::Tooltip;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::window::click_look::{ClickLook, ReactsToClicks as _, edge_inside};
use crate::window::controls::{FocusOutline as _, SMALL_TEXT_SIZE, text_button};
use crate::window::revealing::ScrollsIntoView as _;

const HEADING_TOP: f32 = 16.0;
const SMALL_GAP: f32 = 8.0;
const WIDE_BUTTON_HEIGHT: f32 = 32.0;
const SEGMENT_HEIGHT: f32 = 28.0;
const SEGMENT_GAP: f32 = 2.0;
const SEGMENT_PADDING: f32 = 4.0;
const INLINE_SEGMENT_PADDING: f32 = 9.0;
const COMPACT_SEGMENT_PADDING: f32 = 6.0;
const SEGMENTED_CORNER: f32 = 8.0;
const CORNER: f32 = 6.0;
const UNDERLINED_SIDE_PADDING: f32 = 8.0;
const UNDERLINED_PADDING: f32 = 4.0;
pub const SWITCHED_OFF_OPACITY: f32 = 0.5;
const ROOM_BESIDE_SLIDER: f32 = 8.0;
const SLIDER_HEIGHT: f32 = 24.0;
const HINT_LINE_HEIGHT: f32 = 1.35;

pub struct Choice<Value, Label = &'static str> {
    pub label: Label,
    pub is_chosen: bool,
    pub value: Value,
}

pub struct SegmentLabel {
    pub id: SharedString,
    pub text: SharedString,
}

impl<Label: Into<SharedString>> From<Label> for SegmentLabel {
    fn from(label: Label) -> Self {
        let shown = label.into();
        Self {
            id: shown.clone(),
            text: shown,
        }
    }
}

pub struct SegmentedLook<'look> {
    pub name: &'static str,
    pub colours: &'look WindowColours,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum SegmentLayout {
    Even,
    Snug,
    CompactEven,
}

pub struct InlineSegments<'look> {
    pub look: SegmentedLook<'look>,
    pub layout: SegmentLayout,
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

pub struct UnderlinedName {
    pub id: &'static str,
    pub label: &'static str,
}

pub fn underlined_button(name: UnderlinedName, colours: &WindowColours) -> Stateful<Div> {
    underlined_text(name, colours).reacts_to_clicks(ClickLook::button_without_border(colours))
}

pub fn switched_off_button(
    name: UnderlinedName,
    reason: &'static str,
    colours: &WindowColours,
) -> Stateful<Div> {
    underlined_text(name, colours)
        .text_decoration_none()
        .opacity(SWITCHED_OFF_OPACITY)
        .tooltip(move |window, cx| Tooltip::new(reason).build(window, cx))
}

fn underlined_text(name: UnderlinedName, colours: &WindowColours) -> Stateful<Div> {
    let UnderlinedName { id, label } = name;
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
        .focus_outline(colours)
        .scrolls_into_view()
        .child(label)
}

pub fn segmented<Value, Handler>(
    look: &SegmentedLook<'_>,
    choices: impl IntoIterator<Item = Choice<Value, impl Into<SegmentLabel>>>,
    on_choose: impl Fn(Value) -> Handler,
) -> Stateful<Div>
where
    Handler: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    let style = InlineSegments {
        look: SegmentedLook {
            name: look.name,
            colours: look.colours,
        },
        layout: SegmentLayout::Even,
    };
    inline_segmented(&style, choices, on_choose).mb(sized(SMALL_GAP))
}

pub fn inline_segmented<Value, Handler>(
    style: &InlineSegments<'_>,
    choices: impl IntoIterator<Item = Choice<Value, impl Into<SegmentLabel>>>,
    on_choose: impl Fn(Value) -> Handler,
) -> Stateful<Div>
where
    Handler: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    let segments = choices.into_iter().map(|choice| {
        let handler = on_choose(choice.value);
        segment(choice.label.into(), choice.is_chosen, style)
            .focusable()
            .tab_stop(true)
            .on_click(handler)
    });
    segment_group(style).children(segments.collect::<Vec<_>>())
}

pub fn switched_off_segments<Value>(
    look: &SegmentedLook<'_>,
    choices: impl IntoIterator<Item = Choice<Value, impl Into<SegmentLabel>>>,
) -> Stateful<Div> {
    let style = InlineSegments {
        look: SegmentedLook {
            name: look.name,
            colours: look.colours,
        },
        layout: SegmentLayout::Even,
    };
    let segments = choices
        .into_iter()
        .map(|choice| segment(choice.label.into(), choice.is_chosen, &style));
    segment_group(&style)
        .mb(sized(SMALL_GAP))
        .children(segments.collect::<Vec<_>>())
}

fn segment_group(style: &InlineSegments<'_>) -> Stateful<Div> {
    let look = &style.look;
    div()
        .id(look.name)
        .role(Role::RadioGroup)
        .aria_label(look.name)
        .flex()
        .when(style.layout == SegmentLayout::Snug, |group| {
            group.flex_none()
        })
        .when(style.layout == SegmentLayout::CompactEven, |group| {
            group.w_full()
        })
        .gap(sized(SEGMENT_GAP))
        .p(sized(SEGMENT_GAP))
        .rounded(sized(SEGMENTED_CORNER))
        .bg(look.colours.hover)
}

fn segment(label: SegmentLabel, is_chosen: bool, style: &InlineSegments<'_>) -> Stateful<Div> {
    let SegmentLabel { id, text } = label;
    let look = &style.look;
    let colours = look.colours;
    let selector = format!("{}: {id}", look.name);
    let padding = match style.layout {
        SegmentLayout::Even => SEGMENT_PADDING,
        SegmentLayout::Snug => INLINE_SEGMENT_PADDING,
        SegmentLayout::CompactEven => COMPACT_SEGMENT_PADDING,
    };
    div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector)
        .role(Role::RadioButton)
        .aria_label(text.clone())
        .aria_selected(is_chosen)
        .flex()
        .when(style.layout != SegmentLayout::Snug, |segment| {
            segment.flex_1()
        })
        .when(style.layout == SegmentLayout::Snug, |segment| {
            segment.flex_none()
        })
        .items_center()
        .justify_center()
        .h(sized(SEGMENT_HEIGHT))
        .px(sized(padding))
        .whitespace_nowrap()
        .rounded(sized(CORNER))
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
        .reacts_to_clicks(ClickLook::button_without_border(colours))
        .when(is_chosen, |segment| {
            segment
                .bg(colours.raised)
                .shadow(vec![edge_inside(colours.floating.edge)])
                .text_color(colours.ink)
                .font_weight(FontWeight::SEMIBOLD)
        })
        .focus_outline(colours)
        .scrolls_into_view()
        .child(text)
}

pub fn framed_slider(
    label: &'static str,
    slider: impl IntoElement,
    colours: &WindowColours,
) -> Div {
    let selector = format!("slider: {label}");
    let layer_that_shows_clicks = div()
        .id(SharedString::from(selector.clone()))
        .debug_selector(move || selector)
        .absolute()
        .inset_0()
        .rounded(sized(CORNER))
        .border_1()
        .border_color(transparent_black())
        .reacts_to_clicks(ClickLook::layer_on_top(colours));
    div()
        .relative()
        .flex()
        .items_center()
        .h(sized(SLIDER_HEIGHT))
        .px(sized(ROOM_BESIDE_SLIDER))
        .mx(sized(-ROOM_BESIDE_SLIDER))
        .child(slider)
        .child(layer_that_shows_clicks)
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
