use gpui::{BoxShadow, Hsla, StatefulInteractiveElement, StyleRefinement, Styled, point, px};

use crate::appearance::{FilledColours, WindowColours};

use super::controls::focus_outline;

const EDGE_WIDTH: f32 = 1.0;
const PICTURE_EDGE_WIDTH: f32 = 2.0;

#[derive(Clone)]
pub struct ClickLook {
    pub pointed_at: StyleRefinement,
    pub pressed: StyleRefinement,
}

impl ClickLook {
    pub fn button(colours: &WindowColours) -> Self {
        Self {
            pointed_at: StyleRefinement::default()
                .bg(colours.controls.pointed_at)
                .text_color(colours.ink)
                .border_color(colours.controls.edge),
            pressed: pressed_in(colours).text_color(colours.ink),
        }
    }

    pub fn button_without_border(colours: &WindowColours) -> Self {
        let look = Self::button(colours);
        Self {
            pointed_at: look
                .pointed_at
                .shadow(vec![edge_inside(colours.controls.edge)]),
            ..look
        }
    }

    pub fn filled_button(fill: &FilledColours) -> Self {
        let filled_with = |colour| {
            StyleRefinement::default()
                .bg(colour)
                .text_color(fill.label)
                .border_color(colour)
        };
        Self {
            pointed_at: filled_with(fill.pointed_at),
            pressed: filled_with(fill.pressed),
        }
    }

    pub fn row(colours: &WindowColours) -> Self {
        Self::row_with_edge(colours.controls.edge, colours)
    }

    pub fn row_with_edge(edge: Hsla, colours: &WindowColours) -> Self {
        Self {
            pointed_at: StyleRefinement::default()
                .bg(colours.hover)
                .shadow(vec![edge_inside(edge)]),
            pressed: pressed_in(colours),
        }
    }

    pub fn row_filled_by_the_kit(colours: &WindowColours) -> Self {
        Self {
            pointed_at: StyleRefinement::default().shadow(vec![edge_inside(colours.controls.edge)]),
            pressed: pressed_in(colours),
        }
    }

    pub fn floating_row(colours: &WindowColours) -> Self {
        Self {
            pointed_at: StyleRefinement::default()
                .bg(colours.raised.blend(colours.hover))
                .border_color(colours.controls.edge),
            pressed: pressed_in(colours),
        }
    }

    pub fn layer_on_top(colours: &WindowColours) -> Self {
        let fill = colours.controls.pointed_at;
        Self {
            pointed_at: StyleRefinement::default()
                .bg(fill)
                .border_color(colours.controls.edge),
            pressed: pressed_in(colours).bg(fill),
        }
    }

    pub fn picture(colours: &WindowColours) -> Self {
        Self {
            pointed_at: with_edge_around(colours.ink),
            pressed: with_edge_around(colours.accent),
        }
    }
}

pub trait ReactsToClicks: StatefulInteractiveElement + Styled + Sized {
    fn reacts_to_clicks(self, look: ClickLook) -> Self {
        self.hover(|_| look.pointed_at.clone()).shows_pressing(look)
    }

    fn shows_pressing(self, look: ClickLook) -> Self {
        self.cursor_pointer().active(|_| look.pressed)
    }
}

impl<Control: StatefulInteractiveElement + Styled + Sized> ReactsToClicks for Control {}

fn pressed_in(colours: &WindowColours) -> StyleRefinement {
    StyleRefinement::default()
        .bg(colours.terminal)
        .border_color(colours.accent)
        .shadow(focus_outline(colours))
}

fn with_edge_around(colour: Hsla) -> StyleRefinement {
    let edge = BoxShadow {
        inset: false,
        spread_radius: px(PICTURE_EDGE_WIDTH),
        ..edge_inside(colour)
    };
    StyleRefinement::default()
        .border_color(colour)
        .shadow(vec![edge])
}

pub fn edge_inside(colour: Hsla) -> BoxShadow {
    BoxShadow {
        color: colour,
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(EDGE_WIDTH),
        inset: true,
    }
}
