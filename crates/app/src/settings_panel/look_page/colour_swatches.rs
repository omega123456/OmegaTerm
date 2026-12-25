use gpui::{
    AnyElement, App, Context, Div, FocusHandle, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Role, Stateful, StatefulInteractiveElement as _, Styled as _, div,
    prelude::FluentBuilder as _,
};
use gpui_component::ColorName;
use gpui_component::tooltip::Tooltip;
use omegaterm_engine::contract::colours::Colour;

use crate::app_zoom::sized;
use crate::appearance::{WindowColours, exact_colour};
use crate::terminal_pane::cell_colours::drawing_colour;
use crate::window::click_look::{ClickLook, ReactsToClicks as _};
use crate::window::controls::FocusOutline as _;
use crate::window::in_window::InWindow;
use crate::window::revealing::ScrollsIntoView as _;

use super::colour_picker::ColourPicker;

const HEIGHT: f32 = 20.0;
const GAP: f32 = 4.0;
const CORNER: f32 = 4.0;
const HUES: [ColorName; 9] = [
    ColorName::Gray,
    ColorName::Red,
    ColorName::Orange,
    ColorName::Yellow,
    ColorName::Green,
    ColorName::Cyan,
    ColorName::Blue,
    ColorName::Purple,
    ColorName::Pink,
];
const SHADES: [usize; 11] = [950, 900, 800, 700, 600, 500, 400, 300, 200, 100, 50];
const COLUMNS: usize = SHADES.len();

#[derive(Clone)]
struct Swatch {
    place: usize,
    colour: Colour,
    focus: FocusHandle,
}

pub(super) struct SwatchGrid {
    swatches: Vec<Swatch>,
    reached_with_tab: usize,
}

pub(super) struct GridLook<'drawing, 'app> {
    pub chosen: Colour,
    pub colours: &'drawing WindowColours,
    pub cx: &'drawing Context<'app, ColourPicker>,
}

impl SwatchGrid {
    pub fn new(chosen: Colour, cx: &App) -> Self {
        let swatches: Vec<Swatch> = HUES
            .iter()
            .flat_map(|hue| SHADES.map(|shade| exact_colour(hue.scale(shade))))
            .enumerate()
            .map(|(place, colour)| Swatch {
                place,
                colour,
                focus: cx.focus_handle(),
            })
            .collect();
        let chosen_swatch = swatches.iter().find(|swatch| swatch.colour == chosen);
        Self {
            reached_with_tab: chosen_swatch.map_or(0, |swatch| swatch.place),
            swatches,
        }
    }

    pub fn go_to_next(&mut self, key: &str) -> Option<&FocusHandle> {
        let here = self.reached_with_tab;
        let next = match key {
            "left" => here.checked_sub(1),
            "right" => here.checked_add(1),
            "up" => here.checked_sub(COLUMNS),
            "down" => here.checked_add(COLUMNS),
            _ => None,
        };
        let next_swatch = self.swatches.get(next?)?;
        self.reached_with_tab = next_swatch.place;
        Some(&next_swatch.focus)
    }

    pub const fn reach_with_tab(&mut self, place: usize) {
        self.reached_with_tab = place;
    }

    pub fn drawn(&self, look: &GridLook<'_, '_>) -> AnyElement {
        let rows = self.swatches.chunks(COLUMNS).map(|row| {
            let swatches = row.iter().map(|swatch| self.drawn_swatch(swatch, look));
            div()
                .flex()
                .gap(sized(GAP))
                .children(swatches.collect::<Vec<_>>())
        });
        div()
            .id("palette")
            .role(Role::RadioGroup)
            .aria_label("Palette")
            .on_key_down(look.cx.listener(|picker, event, window, cx| {
                picker.move_in_palette(event, InWindow { window, cx });
            }))
            .flex()
            .flex_col()
            .gap(sized(GAP))
            .children(rows.collect::<Vec<_>>())
            .into_any_element()
    }

    fn drawn_swatch(&self, swatch: &Swatch, look: &GridLook<'_, '_>) -> AnyElement {
        let Swatch {
            place,
            colour,
            focus,
        } = swatch.clone();
        let hex = colour.to_string();
        let selector = format!("swatch-{hex}");
        let is_chosen = colour == look.chosen;
        coloured_square(colour, look.colours)
            .id(selector.clone())
            .debug_selector(move || selector)
            .flex_1()
            .h(sized(HEIGHT))
            .track_focus(&focus.tab_stop(place == self.reached_with_tab))
            .role(Role::RadioButton)
            .aria_label(hex.clone())
            .aria_selected(is_chosen)
            .reacts_to_clicks(ClickLook::picture(look.colours))
            .when(is_chosen, |swatch| swatch.border_color(look.colours.ink))
            .focus_outline(look.colours)
            .scrolls_into_view()
            .tooltip(move |window, cx| Tooltip::new(hex.clone()).build(window, cx))
            .on_click(look.cx.listener(move |picker, _, window, cx| {
                picker.choose_swatch(ChosenSwatch { place, colour }, InWindow { window, cx });
            }))
            .into_any_element()
    }
}

#[derive(Clone, Copy)]
pub(super) struct ChosenSwatch {
    pub place: usize,
    pub colour: Colour,
}

pub(in crate::settings_panel) struct SwatchLook<'look> {
    pub id: String,
    pub label: String,
    pub colours: &'look WindowColours,
}

pub(in crate::settings_panel) fn coloured_square(colour: Colour, colours: &WindowColours) -> Div {
    div()
        .rounded(sized(CORNER))
        .border_1()
        .border_color(colours.line)
        .bg(drawing_colour(colour))
}

pub(in crate::settings_panel) fn swatch_button(
    colour: Colour,
    look: SwatchLook<'_>,
) -> Stateful<Div> {
    let SwatchLook { id, label, colours } = look;
    let selector = id.clone();
    coloured_square(colour, colours)
        .id(id)
        .debug_selector(move || selector)
        .focusable()
        .tab_stop(true)
        .role(Role::Button)
        .aria_label(label)
        .reacts_to_clicks(ClickLook::picture(colours))
        .focus_outline(colours)
        .scrolls_into_view()
}
