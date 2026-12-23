use std::ops::Range;

use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement as _, ParentElement as _, Pixels,
    Role, ScrollStrategy, SharedString, StatefulInteractiveElement as _, Styled as _,
    UniformListScrollHandle, div, px, uniform_list,
};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::requests::PaneRequest;
use omegaterm_engine::contract::snapshot::{Completion, CompletionList, PaneSnapshot};

use super::cell_colours::role_colour;
use super::grid::TextGrid;
use super::pane::TerminalPane;

const MOST_VISIBLE_ENTRIES: usize = 8;
const FEWEST_VISIBLE_ENTRIES: usize = 1;
const GAP_TO_LINE: Pixels = px(4.0);
const COUNT_HEIGHT: Pixels = px(18.0);
const COUNT_TEXT_SIZE: Pixels = px(12.0);
const BORDER: Pixels = px(1.0);
const CORNER: Pixels = px(6.0);
const CHOSEN_BAR_WIDTH: Pixels = px(3.0);
const LINE_OPACITY: f32 = 0.16;

#[derive(Clone, Copy, Debug, PartialEq)]
struct ListPlace {
    top: Pixels,
    height: Pixels,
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
    fn new(grid: &TextGrid, entries: usize) -> Self {
        let line_top = grid.row_origin(grid.output_rows).y - GAP_TO_LINE;
        let end_of_line = grid.output_rows + grid.command_line_rows;
        let line_bottom = grid.row_origin(end_of_line).y + GAP_TO_LINE;
        let room_above = line_top - grid.bounds.top();
        let room_below = grid.bounds.bottom() - line_bottom;
        let height = |room| height_in(room, entries, grid.metrics.height);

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

fn height_in(room: Pixels, entries: usize, row_height: Pixels) -> Pixels {
    let around_entries = COUNT_HEIGHT + BORDER * 2.0;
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
        let place = ListPlace::new(&grid, list.entries.len());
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
        let count = div()
            .flex_none()
            .h(COUNT_HEIGHT)
            .px_2()
            .text_right()
            .text_size(COUNT_TEXT_SIZE)
            .line_height(COUNT_HEIGHT)
            .text_color(role_colour(palette, ColourRole::QuietText))
            .child(count_text(list));
        let box_with_list = div()
            .id("completion-list")
            .role(Role::ListBox)
            .aria_label("Completions")
            .occlude()
            .absolute()
            .top(place.top - self.drawing.pane_bounds.top())
            .left(self.padding())
            .right(self.padding())
            .h(place.height)
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(CORNER)
            .border(BORDER)
            .border_color(ink.opacity(LINE_OPACITY))
            .bg(role_colour(palette, ColourRole::Background))
            .child(entries)
            .child(count);
        Some(box_with_list.into_any_element())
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
        let corner = corner_of_row(position);
        let bar = is_chosen.then(|| {
            div()
                .absolute()
                .rounded_tl(corner)
                .left_0()
                .top_0()
                .h_full()
                .w(CHOSEN_BAR_WIDTH)
                .bg(colour(ColourRole::Accent))
        });
        let choose = cx.listener(move |pane, _, _window, _cx| {
            pane.send(PaneRequest::ChooseCompletion(position));
        });
        let row = div()
            .id(position)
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
            .on_click(choose)
            .child(name)
            .child(description)
            .children(bar);
        Some(row.into_any_element())
    }
}

fn corner_of_row(position: usize) -> Pixels {
    match position {
        0 => CORNER - BORDER,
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
