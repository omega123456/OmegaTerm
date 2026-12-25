use std::path::Path;

use gpui::{
    AnyElement, Div, FontWeight, InteractiveElement as _, IntoElement as _, ParentElement as _,
    Role, SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _, relative,
};
use omegaterm_engine::contract::layout::{Layout, Tab};
use omegaterm_engine::contract::stored_layouts::StoredLayoutId;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::pane_state::short_folder;
use crate::window::click_look::{ClickLook, ReactsToClicks as _};
use crate::window::controls::{FocusOutline as _, SMALL_TEXT_SIZE, chevron};
use crate::window::revealing::ScrollsIntoView as _;
use crate::window::whole_name::name_told_whole_when_cut;

use super::open_entry::OpenEntry;
use super::small_picture::{colour_of_tab, small_picture};

pub const SIDE_PADDING: f32 = 8.0;
const CORNER: f32 = 6.0;
const ROW_PADDING: f32 = 6.0;
const INNER_PADDING: f32 = 4.0;
const GAP: f32 = 10.0;
const SMALL_GAP: f32 = 8.0;
const LINE_PADDING: f32 = 2.0;
const DOT_SIZE: f32 = 8.0;
const INDENT_OF_NOTE: f32 = 16.0;
const LARGEST_SHARE_OF_PLACE: f32 = 0.6;
const PANE_SEPARATOR: &str = " · ";
const MISSING_FOLDER_NOTE: &str = "Folder not found. Its pane opens in your home folder.";

pub struct EntryLook<'entry> {
    pub id: &'entry StoredLayoutId,
    pub name: SharedString,
    pub note: SharedString,
    pub layout: &'entry Layout,
    pub is_open: bool,
}

pub struct EntryTabs<'entry> {
    pub layout: &'entry Layout,
    pub open: &'entry OpenEntry,
    pub home: &'entry Path,
}

pub fn entry_button(look: &EntryLook<'_>, colours: &WindowColours) -> Stateful<Div> {
    let selector = format!("stored-{}", look.id);
    let id = selector.clone();
    entry_line(look.layout, colours)
        .id(id)
        .debug_selector(move || selector)
        .focusable()
        .tab_stop(true)
        .role(Role::Button)
        .aria_label(format!("{}, {}", look.name, look.note))
        .aria_expanded(look.is_open)
        .rounded(sized(CORNER))
        .reacts_to_clicks(ClickLook::row(colours))
        .focus_outline(colours)
        .scrolls_into_view()
        .child(names(look, colours))
        .child(div().text_color(colours.quiet).child(chevron(look.is_open)))
}

pub fn entry_line(layout: &Layout, colours: &WindowColours) -> Div {
    div()
        .flex()
        .w_full()
        .items_center()
        .gap(sized(GAP))
        .px(sized(INNER_PADDING))
        .py(sized(ROW_PADDING))
        .child(small_picture(layout, colours))
}

fn names(look: &EntryLook<'_>, colours: &WindowColours) -> Div {
    div()
        .flex()
        .flex_1()
        .flex_col()
        .min_w_0()
        .child(name_told_whole_when_cut(look.name.clone()).font_weight(FontWeight::MEDIUM))
        .child(quiet_line(look.note.clone(), colours))
}

pub fn quiet_line(text: impl Into<SharedString>, colours: &WindowColours) -> Div {
    div()
        .truncate()
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colours.quiet)
        .child(text.into())
}

pub fn entry_frame(is_open: bool, colours: &WindowColours) -> Div {
    div()
        .rounded(sized(CORNER))
        .when(is_open, |frame| frame.bg(colours.hover))
}

pub fn tab_lines(tabs: &EntryTabs<'_>, colours: &WindowColours) -> Vec<AnyElement> {
    tabs.layout
        .tabs
        .iter()
        .map(|tab| tab_line(tab, tabs, colours))
        .collect()
}

fn tab_line(tab: &Tab, tabs: &EntryTabs<'_>, colours: &WindowColours) -> AnyElement {
    let missing_note = tabs.open.has_missing_folder(tab).then(|| {
        div()
            .pl(sized(INDENT_OF_NOTE))
            .text_size(sized(SMALL_TEXT_SIZE))
            .text_color(colours.statuses.needs_you)
            .child(MISSING_FOLDER_NOTE)
    });
    let dot = div()
        .flex_none()
        .size(sized(DOT_SIZE))
        .rounded_full()
        .bg(colour_of_tab(tab, tabs.layout, colours));
    div()
        .px(sized(SIDE_PADDING))
        .py(sized(LINE_PADDING))
        .child(
            div()
                .flex()
                .items_center()
                .gap(sized(SMALL_GAP))
                .child(dot)
                .child(div().flex_1().min_w_0().truncate().child(tab.name.clone()))
                .child(
                    quiet_line(place_text(tab, tabs.home), colours)
                        .max_w(relative(LARGEST_SHARE_OF_PLACE)),
                ),
        )
        .children(missing_note)
        .into_any_element()
}

fn place_text(tab: &Tab, home: &Path) -> String {
    let panes = tab.splits.panes();
    let folder = panes
        .first()
        .map(|pane| short_folder(&pane.folder, home))
        .unwrap_or_default();
    match panes.len() {
        0 | 1 => folder,
        count => format!("{folder}{PANE_SEPARATOR}{count} panes"),
    }
}

pub fn actions_line(actions: Vec<AnyElement>) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(sized(SMALL_GAP))
        .px(sized(SIDE_PADDING))
        .pt(sized(SMALL_GAP))
        .pb(sized(GAP))
        .children(actions)
}

pub fn same_as_now(colours: &WindowColours) -> AnyElement {
    div()
        .text_color(colours.quiet)
        .child("Same as now")
        .into_any_element()
}

pub fn nothing_yet(text: &'static str, colours: &WindowColours) -> AnyElement {
    div()
        .px(sized(INNER_PADDING))
        .pb(sized(SMALL_GAP))
        .text_color(colours.quiet)
        .child(text)
        .into_any_element()
}

pub fn counts_text(layout: &Layout) -> String {
    let panes = layout.tabs.iter().map(|tab| tab.splits.panes().len()).sum();
    let tabs = counted(layout.tabs.len(), "tab");
    format!("{tabs}, {}", counted(panes, "pane"))
}

fn counted(count: usize, word: &str) -> String {
    match count {
        1 => format!("1 {word}"),
        count => format!("{count} {word}s"),
    }
}
