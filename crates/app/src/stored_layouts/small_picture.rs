use gpui::{Div, Hsla, ParentElement as _, Styled as _, div};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::{Layout, Split, SplitDirection, SplitTree, Tab};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::panes::shown_tab::first_side;

const WIDTH: f32 = 62.0;
const HEIGHT: f32 = 40.0;
const CORNER: f32 = 4.0;
const ROOM_FOR_CORNERS: f32 = 2.0;
const TAB_BAR_WIDTH: f32 = 16.0;
const TAB_BAR_PADDING: f32 = 3.0;
const TAB_LINE_HEIGHT: f32 = 2.0;
const MOST_TAB_LINES: usize = 7;
const PANE_STRENGTH: f32 = 0.32;

pub fn small_picture(layout: &Layout, colours: &WindowColours) -> Div {
    let shown_tab = layout
        .tabs
        .iter()
        .find(|tab| Some(tab.id) == layout.active_tab)
        .or_else(|| layout.tabs.first());
    let panes = shown_tab.map(|tab| {
        let picture = PanesPicture {
            fill: colour_of_tab(tab, layout, colours).opacity(PANE_STRENGTH),
            line: colours.controls.edge,
            added: AddedPanes {
                panes: &[],
                fill: colours.accent,
            },
        };
        picture.of(&tab.splits)
    });
    let tab_lines = layout.tabs.iter().take(MOST_TAB_LINES).map(|tab| {
        div()
            .h(sized(TAB_LINE_HEIGHT))
            .flex_none()
            .bg(colour_of_tab(tab, layout, colours))
    });
    div()
        .flex()
        .flex_none()
        .w(sized(WIDTH))
        .h(sized(HEIGHT))
        .overflow_hidden()
        .rounded(sized(CORNER))
        .border_1()
        .border_color(colours.floating.edge)
        .bg(colours.terminal)
        .child(
            div()
                .flex()
                .flex_none()
                .flex_col()
                .gap(sized(TAB_LINE_HEIGHT))
                .w(sized(TAB_BAR_WIDTH))
                .p(sized(TAB_BAR_PADDING))
                .bg(colours.tab_bar)
                .rounded_l(sized(CORNER))
                .border_r_1()
                .border_color(colours.floating.edge)
                .children(tab_lines),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .p(sized(ROOM_FOR_CORNERS))
                .children(panes),
        )
}

pub fn colour_of_tab(tab: &Tab, layout: &Layout, colours: &WindowColours) -> Hsla {
    layout
        .groups
        .iter()
        .find(|group| Some(group.id) == tab.group)
        .map_or(colours.quiet, |group| colours.group_mark(group.colour))
}

pub struct PanesPicture<'panes> {
    pub fill: Hsla,
    pub line: Hsla,
    pub added: AddedPanes<'panes>,
}

#[derive(Clone, Copy)]
pub struct AddedPanes<'panes> {
    pub panes: &'panes [PaneId],
    pub fill: Hsla,
}

impl PanesPicture<'_> {
    pub fn of(&self, splits: &SplitTree) -> Div {
        match splits {
            SplitTree::Pane(pane) => div().size_full().bg(self.fill_of(pane.id)),
            SplitTree::Split(split) => self.of_split(split),
        }
    }

    fn fill_of(&self, pane: PaneId) -> Hsla {
        if self.added.panes.contains(&pane) {
            return self.added.fill;
        }
        self.fill
    }

    fn of_split(&self, split: &Split) -> Div {
        let is_stacked = split.direction == SplitDirection::Stacked;
        let first = first_side(split.first_share).child(self.of(&split.first));
        let second = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .border_color(self.line)
            .child(self.of(&split.second));
        let whole = div().flex().size_full();
        if is_stacked {
            return whole.flex_col().child(first).child(second.border_t_1());
        }
        whole.child(first).child(second.border_l_1())
    }
}
