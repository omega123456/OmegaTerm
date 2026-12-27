use gpui::{BoxShadow, Styled, point, px};

use crate::appearance::WindowColours;

const WIDE_SHADOW_DROP: f32 = 8.0;
const WIDE_SHADOW_BLUR: f32 = 14.0;
const CLOSE_SHADOW_DROP: f32 = 2.0;
const CLOSE_SHADOW_BLUR: f32 = 3.0;
const DEEP_WIDE_SHADOW_DROP: f32 = 24.0;
const DEEP_WIDE_SHADOW_BLUR: f32 = 60.0;
const DEEP_CLOSE_SHADOW_DROP: f32 = 4.0;
const DEEP_CLOSE_SHADOW_BLUR: f32 = 12.0;
const EDGE_WIDTH: f32 = 1.0;

pub trait FloatsOverWindow: Styled + Sized {
    fn floats_over_window(self, colours: &WindowColours) -> Self {
        self.border_1()
            .border_color(colours.floating.edge)
            .bg(colours.raised)
            .text_color(colours.ink)
            .shadow(floating_shadow(colours))
    }
}

impl<Surface: Styled + Sized> FloatsOverWindow for Surface {}

pub fn floating_shadow(colours: &WindowColours) -> Vec<BoxShadow> {
    vec![
        falling_shadow(WIDE_SHADOW_DROP, WIDE_SHADOW_BLUR, colours),
        falling_shadow(CLOSE_SHADOW_DROP, CLOSE_SHADOW_BLUR, colours),
    ]
}

pub fn deep_floating_shadow(colours: &WindowColours) -> Vec<BoxShadow> {
    vec![
        falling_shadow(DEEP_WIDE_SHADOW_DROP, DEEP_WIDE_SHADOW_BLUR, colours),
        falling_shadow(DEEP_CLOSE_SHADOW_DROP, DEEP_CLOSE_SHADOW_BLUR, colours),
    ]
}

pub fn floating_shadow_and_edge(colours: &WindowColours) -> Vec<BoxShadow> {
    let edge = BoxShadow {
        color: colours.floating.edge,
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(EDGE_WIDTH),
        inset: false,
    };
    [floating_shadow(colours), vec![edge]].concat()
}

fn falling_shadow(drop: f32, blur: f32, colours: &WindowColours) -> BoxShadow {
    BoxShadow {
        color: colours.floating.shadow,
        offset: point(px(0.0), px(drop)),
        blur_radius: px(blur),
        spread_radius: px(0.0),
        inset: false,
    }
}
