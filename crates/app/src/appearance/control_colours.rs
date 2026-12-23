use gpui::{Hsla, black};
use omegaterm_engine::contract::colours::Colour;
use omegaterm_engine::settings::contrast::{furthest_from, is_dark, mix};

use super::window_colours::hsla_of;

const EDGE_STRENGTH: f32 = 0.55;
const POINTED_AT_STRENGTH: f32 = 0.12;
const FLOATING_EDGE_STRENGTH: f32 = 0.3;
const POINTED_AT_THOUSANDTHS: u32 = 350;
const PRESSED_THOUSANDTHS: u32 = 100;
const SHADOW_ON_DARK: f32 = 0.55;
const SHADOW_ON_LIGHT: f32 = 0.28;
const VEIL_ON_DARK: f32 = 0.5;
const VEIL_ON_LIGHT: f32 = 0.35;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ControlColours {
    pub edge: Hsla,
    pub pointed_at: Hsla,
    pub main: FilledColours,
    pub dangerous: FilledColours,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FilledColours {
    pub resting: Hsla,
    pub pointed_at: Hsla,
    pub pressed: Hsla,
    pub label: Hsla,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FloatingColours {
    pub edge: Hsla,
    pub shadow: Hsla,
    pub veil: Hsla,
}

impl ControlColours {
    pub(super) fn with_ink(ink: Hsla, main: FilledColours, dangerous: FilledColours) -> Self {
        Self {
            edge: ink.opacity(EDGE_STRENGTH),
            pointed_at: ink.opacity(POINTED_AT_STRENGTH),
            main,
            dangerous,
        }
    }
}

impl FilledColours {
    pub(super) fn new(fill: Colour, label: Colour) -> Self {
        let away_from_label = furthest_from(label);
        Self {
            resting: hsla_of(fill),
            pointed_at: hsla_of(mix(fill, away_from_label, POINTED_AT_THOUSANDTHS)),
            pressed: hsla_of(mix(fill, label, PRESSED_THOUSANDTHS)),
            label: hsla_of(label),
        }
    }
}

impl FloatingColours {
    pub(super) fn over(background: Colour, ink: Hsla) -> Self {
        let is_over_dark = is_dark(background);
        let shadow_strength = match is_over_dark {
            true => SHADOW_ON_DARK,
            false => SHADOW_ON_LIGHT,
        };
        let veil_strength = match is_over_dark {
            true => VEIL_ON_DARK,
            false => VEIL_ON_LIGHT,
        };
        Self {
            edge: ink.opacity(FLOATING_EDGE_STRENGTH),
            shadow: black().opacity(shadow_strength),
            veil: black().opacity(veil_strength),
        }
    }
}
