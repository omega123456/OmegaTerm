use std::ops::Range;

use gpui::{
    AnyElement, Bounds, Context, ElementId, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Pixels, Rems, Role, ScrollStrategy, SharedString,
    StatefulInteractiveElement as _, Styled as _, UniformListScrollHandle, div, px, uniform_list,
};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::ColourPalette;
use omegaterm_engine::contract::requests::PaneRequest;
use omegaterm_engine::contract::snapshot::{Completion, CompletionList, PaneSnapshot};

use crate::app_zoom::{AppZoom, sized};
use crate::appearance::WindowColours;
use crate::panes::divider::GRAB_MARGIN;
use crate::window::click_look::{ClickLook, ReactsToClicks as _};

use super::cell_colours::role_colour;
use super::grid::TextGrid;
use super::pane::TerminalPane;

const MOST_VISIBLE_ENTRIES: usize = 8;
const FEWEST_VISIBLE_ENTRIES: usize = 1;
const GAP_TO_LINE: Pixels = px(4.0);
const COUNT_HEIGHT: Pixels = px(18.0);
const COUNT_TEXT_SIZE: Rems = sized(12.0);
const BORDER: Pixels = px(1.0);
const CORNER: Pixels = px(6.0);
const CHOSEN_BAR_WIDTH: Pixels = px(3.0);
const LINE_OPACITY: f32 = 0.16;
const SOLID: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct ListPlace {
    top: Pixels,
    height: Pixels,
}

struct RoomForList<'grid> {
    grid: &'grid TextGrid,
    clear_of_dividers: Bounds<Pixels>,
}

#[derive(Clone, Copy)]
struct EntryColours {
    background: ColourRole,
    prefix: ColourRole,
    completion: ColourRole,
    description: ColourRole,
}

const USUAL_COLOURS: EntryColours = EntryColours {
    background: ColourRole::FishPagerColorBackground,
    prefix: ColourRole::FishPagerColorPrefix,
    completion: ColourRole::FishPagerColorCompletion,
    description: ColourRole::FishPagerColorDescription,
};
const EVERY_OTHER_COLOURS: EntryColours = EntryColours {
    background: ColourRole::FishPagerColorSecondaryBackground,
    prefix: ColourRole::FishPagerColorSecondaryPrefix,
    completion: ColourRole::FishPagerColorSecondaryCompletion,
    description: ColourRole::FishPagerColorSecondaryDescription,
};
const CHOSEN_COLOURS: EntryColours = EntryColours {
    background: ColourRole::FishPagerColorSelectedBackground,
    prefix: ColourRole::FishPagerColorSelectedPrefix,
    completion: ColourRole::FishPagerColorSelectedCompletion,
    description: ColourRole::FishPagerColorSelectedDescription,
};

pub fn completions(snapshot: &PaneSnapshot) -> Option<&CompletionList> {
    snapshot.command_line.as_ref()?.completions.as_ref()
}

pub fn show_chosen_entry(snapshot: &PaneSnapshot, scroll: &UniformListScrollHandle) {
    let chosen = completions(snapshot).and_then(|list| list.selected);
    if let Some(chosen) = chosen {
        scroll.scroll_to_item(chosen, ScrollStrategy::Nearest);
    }
}

impl ListPlace {
    fn new(room: &RoomForList<'_>, entries: usize) -> Self {
        let RoomForList {
            grid,
            clear_of_dividers,
        } = room;
        let gap = grid.zoom.enlarge(GAP_TO_LINE);
        let line_top = grid.row_origin(grid.output_rows).y - gap;
        let end_of_line = grid.output_rows + grid.command_line_rows;
        let line_bottom = grid.row_origin(end_of_line).y + gap;
        let room_above = line_top - clear_of_dividers.top();
        let room_below = clear_of_dividers.bottom() - line_bottom;
        let height = |room| height_in(room, entries, grid);

        let fits_below = height(Pixels::MAX) <= room_below;
        if fits_below || room_below >= room_above {
            return Self {
                top: line_bottom,
                height: height(room_below),
            };
        }
        Self {
            top: line_top - height(room_above),
            height: height(room_above),
        }
    }
}

fn height_in(room: Pixels, entries: usize, grid: &TextGrid) -> Pixels {
    let row_height = grid.metrics.height;
    let around_entries = grid.zoom.enlarge(COUNT_HEIGHT) + BORDER * 2.0;
    let rows_with_room = usize::from(px((room - around_entries) / row_height));
    let visible_entries = entries
        .min(MOST_VISIBLE_ENTRIES)
        .min(rows_with_room)
        .max(FEWEST_VISIBLE_ENTRIES);
    row_height * visible_entries + around_entries
}

impl TerminalPane {
    pub(super) fn completion_list(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let list = completions(&self.snapshot)?;
        let grid = self.drawing.grid?.show(&self.snapshot);
        let edge_distance = self.distance_of_list_from_edges();
        let room = RoomForList {
            grid: &grid,
            clear_of_dividers: self.drawing.pane_bounds.inset(edge_distance),
        };
        let place = ListPlace::new(&room, list.entries.len());
        let palette = &self.look.palette;
        let ink = role_colour(palette, ColourRole::Foreground);
        let draw_entries = cx.processor(|pane, visible: Range<usize>, _window, cx| {
            visible
                .filter_map(|position| pane.completion_entry(position, cx))
                .collect()
        });
        let rows = uniform_list("completions", list.entries.len(), draw_entries)
            .track_scroll(&self.completion_scroll)
            .size_full();
        let entries = div()
            .flex_1()
            .min_h_0()
            .font_family(self.look.settings.look.font_family.clone())
            .text_size(grid.metrics.font_size)
            .line_height(grid.metrics.height)
            .child(rows);
        let count_height = grid.zoom.enlarge(COUNT_HEIGHT);
        let count = div()
            .flex_none()
            .h(count_height)
            .px_2()
            .text_right()
            .text_size(COUNT_TEXT_SIZE)
            .line_height(count_height)
            .text_color(role_colour(palette, ColourRole::QuietText))
            .child(count_text(list));
        let box_with_list = div()
            .id("completion-list")
            .debug_selector(|| "completion-list".into())
            .role(Role::ListBox)
            .aria_label("Completions")
            .occlude()
            .absolute()
            .top(place.top - self.drawing.pane_bounds.top())
            .left(edge_distance)
            .right(edge_distance)
            .h(place.height)
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(grid.zoom.enlarge(CORNER))
            .border(BORDER)
            .border_color(ink.opacity(LINE_OPACITY))
            .bg(role_colour(palette, ColourRole::Background))
            .child(entries)
            .child(count);
        Some(box_with_list.into_any_element())
    }

    fn distance_of_list_from_edges(&self) -> Pixels {
        let reach_of_dividers = self.zoom().enlarge(px(GRAB_MARGIN));
        self.padding().max(reach_of_dividers)
    }

    fn completion_entry(&self, position: usize, cx: &Context<Self>) -> Option<AnyElement> {
        let list = completions(&self.snapshot)?;
        let entry = list.entries.get(position)?;
        let is_chosen = list.selected == Some(position);
        let colours = entry_colours(is_chosen, position);
        let colour = |role| role_colour(&self.look.palette, role);
        let prefix_length = shared_length(entry, &list.shared_prefix);
        let (prefix, rest) = entry.text.split_at(prefix_length);
        let name = div()
            .flex()
            .flex_none()
            .child(div().text_color(colour(colours.prefix)).child(own(prefix)))
            .child(
                div()
                    .text_color(colour(colours.completion))
                    .child(own(rest)),
            );
        let description = div()
            .truncate()
            .text_color(colour(colours.description))
            .child(own(entry.description.as_deref().unwrap_or_default()));
        let corner = corner_of_row(position, self.zoom());
        let bar = is_chosen.then(|| {
            div()
                .absolute()
                .rounded_tl(corner)
                .left_0()
                .top_0()
                .h_full()
                .w(self.zoom().enlarge(CHOSEN_BAR_WIDTH))
                .bg(colour(ColourRole::Accent))
        });
        let choose = cx.listener(move |pane, _, _window, _cx| {
            pane.send(PaneRequest::ChooseCompletion(position));
        });
        let number = u64::try_from(position).unwrap_or(u64::MAX);
        let look = look_of_row(&self.look.palette);
        let row = div()
            .id(ElementId::NamedInteger("completion".into(), number))
            .debug_selector(move || format!("completion-{number}"))
            .role(Role::ListBoxOption)
            .aria_label(own(&entry.text))
            .relative()
            .rounded_t(corner)
            .flex()
            .w_full()
            .justify_between()
            .gap_3()
            .px_2()
            .overflow_hidden()
            .whitespace_nowrap()
            .bg(colour(colours.background))
            .reacts_to_clicks(look)
            .on_click(choose)
            .child(name)
            .child(description)
            .children(bar);
        Some(row.into_any_element())
    }
}

fn look_of_row(palette: &ColourPalette) -> ClickLook {
    let look = ClickLook::row(&WindowColours::new(palette, SOLID));
    ClickLook {
        pressed: look
            .pressed
            .bg(role_colour(palette, CHOSEN_COLOURS.background)),
        ..look
    }
}

fn corner_of_row(position: usize, zoom: AppZoom) -> Pixels {
    match position {
        0 => zoom.enlarge(CORNER) - BORDER,
        _ => px(0.0),
    }
}

fn own(text: &str) -> SharedString {
    SharedString::from(text.to_owned())
}

const fn entry_colours(is_chosen: bool, position: usize) -> EntryColours {
    if is_chosen {
        return CHOSEN_COLOURS;
    }
    if position.is_multiple_of(2) {
        return USUAL_COLOURS;
    }
    EVERY_OTHER_COLOURS
}

fn shared_length(entry: &Completion, shared_prefix: &str) -> usize {
    let start = entry.text.get(..shared_prefix.len());
    let is_shared = start.is_some_and(|start| start.eq_ignore_ascii_case(shared_prefix));
    usize::from(is_shared) * shared_prefix.len()
}

fn count_text(list: &CompletionList) -> SharedString {
    let total = list.entries.len();
    list.selected
        .map_or_else(
            || format!("{total} matches"),
            |selected| format!("{} of {total}", selected + 1),
        )
        .into()
}
