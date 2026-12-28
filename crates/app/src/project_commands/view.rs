use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, Entity, FocusHandle, FontWeight, Hsla, InteractiveElement as _,
    IntoElement as _, MouseButton, ParentElement as _, Role, SharedString, Stateful,
    StatefulInteractiveElement as _, StyleRefinement, Styled as _, Window, div,
    prelude::FluentBuilder as _, px, relative, rgb,
};
use gpui_component::input::{Input, InputState};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::project_commands::{SourceNotice, SourceNoticeKind};
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::app_zoom::{drawn_length, sized};
use crate::appearance::WindowColours;
use crate::application::state::Application;
use crate::icons::{ControlIcon, control_icon};
use crate::window::click_look::{ClickLook, ReactsToClicks as _, edge_inside};
use crate::window::controls::{FocusOutline as _, SMALL_TEXT_SIZE, focus_outline};
use crate::window::floating::deep_floating_shadow;
use crate::window::revealing::ScrollsIntoView as _;
use crate::window::search_popup::SELECTED_TINT;

use super::model::{
    ActionAvailability, CommandPreview, ListedRow, PreviewFact, enter_key_label, key_label,
    new_tab_key_label,
};

pub const SEARCH_LABEL: &str = "Find a project command";
pub const ROWS_PADDING: f32 = 6.0;
pub const LIST_MAX_HEIGHT: f32 = 310.0;

const PALETTE_WIDTH: f32 = 600.0;
const OUTER_MARGIN: f32 = 12.0;
const BOTH_SIDES: f32 = 2.0;
const TOP_OFFSET: f32 = 48.0;
const BOTTOM_MARGIN: f32 = 24.0;
const SHORT_TOP_OFFSET: f32 = 14.0;
const SHORT_BOTTOM_MARGIN: f32 = 14.0;
const SHORT_WINDOW_HEIGHT: f32 = 360.0;
const FRAME_CORNER: f32 = 12.0;

const SEARCH_HEIGHT: f32 = 48.0;
const SEARCH_TEXT_SIZE: f32 = 16.0;
const SEARCH_ICON_SIZE: f32 = 16.0;
const SEARCH_LEFT_PADDING: f32 = 16.0;
const SEARCH_RIGHT_PADDING: f32 = 10.0;
const SEARCH_GAP: f32 = 10.0;

const GROUP_TOP_PADDING: f32 = 8.0;
const GROUP_BOTTOM_PADDING: f32 = 4.0;
const GROUP_SIDE_PADDING: f32 = 10.0;
const GROUP_GAP: f32 = 10.0;

const ROW_HEIGHT: f32 = 34.0;
const ROW_GAP: f32 = 12.0;
const ROW_SIDE_PADDING: f32 = 10.0;
const ROW_TOP_PADDING: f32 = 4.0;
const ROW_CORNER: f32 = 8.0;
const ROW_NAME_MAX_SHARE: f32 = 0.6;
const SELECTED_EDGE_STRENGTH: f32 = 0.55;
const MONO_TEXT_SIZE: f32 = 13.0;
const PREVIEW_TEXT_SIZE: f32 = 14.0;

const NOTE_SIDE_PADDING: f32 = 10.0;
const NOTE_TOP_PADDING: f32 = 4.0;
const NOTE_BOTTOM_PADDING: f32 = 6.0;

const PREVIEW_SIDE_PADDING: f32 = 16.0;
const PREVIEW_TOP_PADDING: f32 = 11.0;
const PREVIEW_FACT_GAP: f32 = 12.0;
const PREVIEW_ROW_GAP: f32 = 3.0;
const PREVIEW_LABEL_WIDTH: f32 = 64.0;
const PREVIEW_SURFACE_MIX: f32 = 0.6;

const EMPTY_TOP_PADDING: f32 = 28.0;
const EMPTY_SIDE_PADDING: f32 = 18.0;
const EMPTY_TITLE_GAP: f32 = 4.0;

const FOOTER_GAP: f32 = 14.0;
const FOOTER_ROW_GAP: f32 = 6.0;
const FOOTER_SIDE_PADDING: f32 = 14.0;
const FOOTER_TOP_PADDING: f32 = 8.0;
const HINT_GAP: f32 = 6.0;
const CAP_SIDE_PADDING: f32 = 6.0;
const CAP_BUTTON_SIDE_PADDING: f32 = 8.0;
const CAP_BUTTON_TOP_PADDING: f32 = 3.0;
const CAP_CORNER: f32 = 5.0;
const CAP_HEIGHT: f32 = 20.0;
const DISABLED_OPACITY: f32 = 0.45;

pub(super) type CloseAction = Rc<dyn Fn(&mut App)>;
pub(super) type PaletteAction = Rc<dyn Fn(&mut App)>;

#[derive(Clone)]
pub(super) struct PaletteStyle {
    pub colours: WindowColours,
    pub mono_font: SharedString,
    pub command_colour: Hsla,
}

impl PaletteStyle {
    pub fn of(application: &Application) -> Self {
        let colours = *application.appearance().colours();
        let command = application
            .appearance()
            .palette()
            .colour(ColourRole::FishColorCommand);
        Self {
            colours,
            mono_font: application.settings().look.font_family.clone().into(),
            command_colour: rgb(command.to_hex()).into(),
        }
    }
}

pub(super) struct PaletteFrame {
    pub focus: FocusHandle,
    pub close: CloseAction,
    pub colours: WindowColours,
}

pub(super) struct SearchBar<'bar> {
    pub input: &'bar Entity<InputState>,
    pub close: CloseAction,
}

pub(super) struct FooterActions {
    pub insert: PaletteAction,
    pub new_tab: PaletteAction,
    pub split_right: PaletteAction,
    pub split_down: PaletteAction,
}

pub(super) fn is_short_window(window: &Window) -> bool {
    window.viewport_size().height < drawn_length(SHORT_WINDOW_HEIGHT, window)
}

impl PaletteFrame {
    pub fn around(self, parts: Vec<AnyElement>, window: &Window) -> AnyElement {
        let colours = &self.colours;
        let viewport = window.viewport_size();
        let is_short = is_short_window(window);
        let top_inset = match is_short {
            true => drawn_length(SHORT_TOP_OFFSET, window),
            false => drawn_length(TOP_OFFSET, window),
        };
        let bottom_inset = match is_short {
            true => drawn_length(SHORT_BOTTOM_MARGIN, window),
            false => drawn_length(BOTTOM_MARGIN, window),
        };
        let side_margin = drawn_length(OUTER_MARGIN * BOTH_SIDES, window);
        let width =
            drawn_length(PALETTE_WIDTH, window).min((viewport.width - side_margin).max(px(0.0)));
        let max_height = (viewport.height - top_inset - bottom_inset).max(px(0.0));
        let close_beside = Rc::clone(&self.close);
        let palette = div()
            .id("project-commands-list")
            .debug_selector(|| "project-commands-list".into())
            .role(Role::Dialog)
            .aria_label("Project commands")
            .track_focus(&self.focus)
            .w(width)
            .max_h(max_height)
            .flex()
            .flex_col()
            .rounded(sized(FRAME_CORNER))
            .overflow_hidden()
            .border_1()
            .border_color(colours.floating.edge)
            .bg(colours.tab_bar)
            .text_color(colours.ink)
            .shadow(deep_floating_shadow(colours))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .children(parts);
        div()
            .id("around-project-commands-list")
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .items_start()
            .pt(top_inset)
            .pb(bottom_inset)
            .bg(colours.floating.veil)
            .occlude()
            .on_mouse_down(MouseButton::Left, move |_, _, cx| close_beside(cx))
            .child(palette)
            .into_any_element()
    }
}

pub(super) fn search_bar(bar: SearchBar<'_>, colours: &WindowColours) -> AnyElement {
    let icon = control_icon(ControlIcon::Search)
        .flex_none()
        .size(sized(SEARCH_ICON_SIZE))
        .text_color(colours.quiet);
    let field = Input::new(bar.input)
        .appearance(false)
        .aria_label(SEARCH_LABEL)
        .p_0()
        .text_size(sized(SEARCH_TEXT_SIZE))
        .text_color(colours.ink);
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(sized(SEARCH_GAP))
        .h(sized(SEARCH_HEIGHT))
        .pl(sized(SEARCH_LEFT_PADDING))
        .pr(sized(SEARCH_RIGHT_PADDING))
        .border_b_1()
        .border_color(colours.line)
        .child(icon)
        .child(
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .h_full()
                .child(field),
        )
        .child(close_keycap(bar.close, colours))
        .into_any_element()
}

pub(super) fn group_header(title: String, detail: String, colours: &WindowColours) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(sized(GROUP_GAP))
        .px(sized(GROUP_SIDE_PADDING))
        .pt(sized(GROUP_TOP_PADDING))
        .pb(sized(GROUP_BOTTOM_PADDING))
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
        .child(
            div()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colours.ink)
                .child(title),
        )
        .when(!detail.is_empty(), |header| {
            header.child(div().flex_none().child(detail))
        })
        .into_any_element()
}

pub(super) fn notice_line(notice: &SourceNotice, colours: &WindowColours) -> AnyElement {
    let text_colour = match notice.kind {
        SourceNoticeKind::Unreadable => colours.statuses.failed,
        SourceNoticeKind::Partial => colours.statuses.needs_you,
    };
    div()
        .px(sized(NOTE_SIDE_PADDING))
        .pt(sized(NOTE_TOP_PADDING))
        .pb(sized(NOTE_BOTTOM_PADDING))
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(text_colour)
        .child(notice.message.clone())
        .into_any_element()
}

pub(super) fn command_row(row: &ListedRow, selected: bool, style: &PaletteStyle) -> Stateful<Div> {
    let colours = &style.colours;
    let selector = format!("project-command-row-{}", row.index);
    let selected_fill = colours.tab_bar.blend(colours.accent.opacity(SELECTED_TINT));
    let selected_edge = colours.accent.opacity(SELECTED_EDGE_STRENGTH);
    div()
        .id(selector.clone())
        .debug_selector(move || selector)
        .role(Role::Button)
        .aria_label(row_accessible_name(row))
        .aria_selected(selected)
        .scrolls_into_view()
        .flex()
        .flex_none()
        .items_center()
        .gap(sized(ROW_GAP))
        .min_h(sized(ROW_HEIGHT))
        .px(sized(ROW_SIDE_PADDING))
        .py(sized(ROW_TOP_PADDING))
        .rounded(sized(ROW_CORNER))
        .when(selected, |item| {
            item.bg(selected_fill)
                .shadow(vec![edge_inside(selected_edge)])
                .cursor_pointer()
        })
        .when(!selected, |item| {
            item.reacts_to_clicks(row_click_look(colours))
        })
        .child(row_name_cell(row, style))
        .child(row_subtitle_cell(row, style))
        .children(row_badge_cell(row, colours))
        .children(row_source_tag_cell(row, colours))
}

fn row_name_cell(row: &ListedRow, style: &PaletteStyle) -> Div {
    let is_disabled = !row.command.is_safe_name;
    div()
        .flex_none()
        .max_w(relative(ROW_NAME_MAX_SHARE))
        .truncate()
        .font_family(style.mono_font.clone())
        .text_size(sized(MONO_TEXT_SIZE))
        .when(!is_disabled, |text| text.font_weight(FontWeight::SEMIBOLD))
        .when(is_disabled, |text| text.text_color(style.colours.quiet))
        .child(row.command.name.clone())
}

fn row_subtitle_cell(row: &ListedRow, style: &PaletteStyle) -> Div {
    let subtitle_text = row
        .command
        .subtitle
        .clone()
        .filter(|_| row.command.is_safe_name)
        .unwrap_or_default();
    div()
        .flex_1()
        .min_w_0()
        .truncate()
        .font_family(style.mono_font.clone())
        .text_size(sized(MONO_TEXT_SIZE))
        .text_color(style.colours.quiet)
        .child(subtitle_text)
}

fn row_badge_cell(row: &ListedRow, colours: &WindowColours) -> Option<Div> {
    row.badge.as_ref().map(|badge| {
        div()
            .flex_none()
            .text_size(sized(SMALL_TEXT_SIZE))
            .text_color(colours.statuses.needs_you)
            .child(badge.clone())
    })
}

fn row_source_tag_cell(row: &ListedRow, colours: &WindowColours) -> Option<Div> {
    row.source_tag.as_ref().map(|tag| {
        div()
            .flex_none()
            .text_size(sized(SMALL_TEXT_SIZE))
            .text_color(colours.quiet)
            .child(tag.clone())
    })
}

fn row_accessible_name(row: &ListedRow) -> String {
    let parts = [
        Some(row.command.name.as_str()),
        Some(row.command.source_label.as_str()),
        row.badge.as_deref(),
    ];
    parts.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

pub(super) fn empty_message(
    title: &'static str,
    note: &'static str,
    colours: &WindowColours,
) -> AnyElement {
    div()
        .id("project-commands-empty")
        .role(Role::Status)
        .aria_label(title)
        .flex()
        .flex_col()
        .items_center()
        .px(sized(EMPTY_SIDE_PADDING))
        .py(sized(EMPTY_TOP_PADDING))
        .text_center()
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
        .child(
            div()
                .mb(sized(EMPTY_TITLE_GAP))
                .text_color(colours.ink)
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(note)
        .into_any_element()
}

pub(super) fn preview_box(preview: &CommandPreview, style: &PaletteStyle) -> AnyElement {
    let colours = &style.colours;
    let background = colours
        .tab_bar
        .blend(colours.terminal.opacity(PREVIEW_SURFACE_MIX));
    let (program, rest) = split_program_word(&preview.invocation);
    let command_line = div()
        .flex()
        .flex_wrap()
        .font_family(style.mono_font.clone())
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(sized(PREVIEW_TEXT_SIZE))
        .child(div().text_color(style.command_colour).child(program))
        .when(!rest.is_empty(), |line| line.child(rest));
    div()
        .id("project-commands-preview")
        .flex()
        .flex_none()
        .flex_col()
        .gap(sized(PREVIEW_ROW_GAP))
        .px(sized(PREVIEW_SIDE_PADDING))
        .py(sized(PREVIEW_TOP_PADDING))
        .border_t_1()
        .border_color(colours.line)
        .bg(background)
        .child(command_line)
        .children(
            preview
                .facts
                .iter()
                .map(|fact| preview_fact_row(fact, style)),
        )
        .into_any_element()
}

fn split_program_word(invocation: &str) -> (String, String) {
    match invocation.find(' ') {
        Some(space) => (
            invocation[..space].to_owned(),
            invocation[space..].to_owned(),
        ),
        None => (invocation.to_owned(), String::new()),
    }
}

fn preview_fact_row(fact: &PreviewFact, style: &PaletteStyle) -> Div {
    let colours = &style.colours;
    div()
        .flex()
        .items_start()
        .gap(sized(PREVIEW_FACT_GAP))
        .text_size(sized(SMALL_TEXT_SIZE))
        .child(
            div()
                .flex_none()
                .w(sized(PREVIEW_LABEL_WIDTH))
                .text_color(colours.quiet)
                .child(fact.label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_family(style.mono_font.clone())
                .text_color(colours.ink)
                .child(fact.value.clone()),
        )
}

pub(super) fn footer_bar(
    application: &Application,
    availability: &ActionAvailability,
    actions: FooterActions,
) -> AnyElement {
    let colours = application.appearance().colours();
    let buttons = footer_buttons(application, availability, actions);
    div()
        .id("project-commands-footer")
        .flex()
        .flex_none()
        .flex_col()
        .gap(sized(FOOTER_ROW_GAP))
        .px(sized(FOOTER_SIDE_PADDING))
        .py(sized(FOOTER_TOP_PADDING))
        .border_t_1()
        .border_color(colours.line)
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(sized(FOOTER_GAP))
                .children(buttons),
        )
        .children(availability.reason.as_ref().map(|reason| {
            div()
                .text_color(colours.statuses.needs_you)
                .child(reason.clone())
        }))
        .into_any_element()
}

fn footer_buttons(
    application: &Application,
    availability: &ActionAvailability,
    actions: FooterActions,
) -> Vec<Stateful<Div>> {
    let colours = application.appearance().colours();
    let platform = application.platform();
    let right_key = key_label(application, ShortcutAction::SplitRight);
    let down_key = key_label(application, ShortcutAction::SplitDown);
    let insert = FooterButton {
        id: "project-command-insert",
        keys: enter_key_label(platform).to_owned(),
        label: "Put on command line",
        enabled: availability.can_insert,
        action: actions.insert,
    };
    let new_tab = (!availability.hides_new_panes).then(|| FooterButton {
        id: "project-command-new-tab",
        keys: new_tab_key_label(platform).to_owned(),
        label: "New tab",
        enabled: availability.can_new_tab,
        action: actions.new_tab,
    });
    let split_right =
        (!availability.hides_new_panes && !right_key.is_empty()).then(|| FooterButton {
            id: "project-command-split-right",
            keys: right_key,
            label: "Split right",
            enabled: availability.can_split_right,
            action: actions.split_right,
        });
    let split_down =
        (!availability.hides_new_panes && !down_key.is_empty()).then(|| FooterButton {
            id: "project-command-split-down",
            keys: down_key,
            label: "Split down",
            enabled: availability.can_split_down,
            action: actions.split_down,
        });
    [Some(insert), new_tab, split_right, split_down]
        .into_iter()
        .flatten()
        .map(|button| footer_action(button, colours))
        .collect()
}

struct FooterButton {
    id: &'static str,
    keys: String,
    label: &'static str,
    enabled: bool,
    action: PaletteAction,
}

fn footer_action(button: FooterButton, colours: &WindowColours) -> Stateful<Div> {
    let action = button.action;
    let enabled = button.enabled;
    div()
        .id(button.id)
        .debug_selector(move || button.id.into())
        .role(Role::Button)
        .aria_label(button.label)
        .flex()
        .flex_none()
        .items_center()
        .gap(sized(HINT_GAP))
        .when(!enabled, |item| item.opacity(DISABLED_OPACITY))
        .when(enabled, |item| {
            item.cursor_pointer().on_click(move |_, _, cx| action(cx))
        })
        .child(keycap(button.keys, colours))
        .child(button.label)
}

fn close_keycap(close: CloseAction, colours: &WindowColours) -> Stateful<Div> {
    div()
        .id("close-project-commands")
        .debug_selector(|| "close-project-commands".into())
        .role(Role::Button)
        .aria_label("Close project commands")
        .focusable()
        .tab_stop(false)
        .focus_outline(colours)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .px(sized(CAP_BUTTON_SIDE_PADDING))
        .py(sized(CAP_BUTTON_TOP_PADDING))
        .rounded(sized(CAP_CORNER))
        .border_1()
        .border_color(colours.line)
        .bg(colours.tab_bar.blend(colours.hover))
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
        .reacts_to_clicks(ClickLook::button(colours))
        .on_click(move |_, _, cx| close(cx))
        .child("esc")
}

fn keycap(label: String, colours: &WindowColours) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(sized(CAP_HEIGHT))
        .px(sized(CAP_SIDE_PADDING))
        .rounded(sized(CAP_CORNER))
        .border_1()
        .border_color(colours.line)
        .bg(colours.tab_bar.blend(colours.hover))
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
        .child(label)
}

fn row_click_look(colours: &WindowColours) -> ClickLook {
    ClickLook {
        pointed_at: StyleRefinement::default().bg(colours.tab_bar.blend(colours.hover)),
        pressed: StyleRefinement::default()
            .bg(colours.terminal)
            .shadow(focus_outline(colours)),
    }
}
