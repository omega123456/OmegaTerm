use gpui::Hsla;
use omegaterm_app::appearance::{WindowColours, exact_colour};
use omegaterm_engine::contract::settings::ThemeName;
use omegaterm_engine::settings::contrast::contrast_ratio;

use super::theme_colours::{colours_of, places_of_buttons};

const SMALLEST_CHANGE_OF_A_FILL: f64 = 1.2;
const SMALLEST_CONTRAST_OF_AN_EDGE: f64 = 3.0;
const SMALLEST_CONTRAST_OF_A_FLOATING_EDGE: f64 = 2.0;
const SMALLEST_STEP_ABOVE_THE_WINDOW: f64 = 1.15;
const SMALLEST_STEP_ABOVE_A_DIMMED_WINDOW: f64 = 1.2;
const SMALLEST_DIMMING: f64 = 1.5;

struct Difference {
    what: String,
    one: Hsla,
    other: Hsla,
    smallest: f64,
}

impl Difference {
    fn problem(&self) -> Option<String> {
        let ratio = contrast_ratio(exact_colour(self.one), exact_colour(self.other));
        let is_too_small = ratio < self.smallest;
        is_too_small.then(|| format!("{}: {ratio:.2}", self.what))
    }
}

fn assert_visible_in_every_theme(differences_in: fn(&WindowColours) -> Vec<Difference>) {
    let problems: Vec<String> = ThemeName::ALL
        .iter()
        .flat_map(|theme| {
            differences_in(&colours_of(*theme))
                .into_iter()
                .filter_map(|difference| difference.problem())
                .map(move |problem| format!("{theme}: {problem}"))
        })
        .collect();

    assert!(problems.is_empty(), "{problems:#?}");
}

fn pointed_at_and_pressed(colours: &WindowColours) -> Vec<Difference> {
    places_of_buttons(colours)
        .into_iter()
        .flat_map(|place| {
            let button = place.colour.blend(colours.controls.pointed_at);
            let row = place.colour.blend(colours.hover);
            [
                Difference {
                    what: format!("fill of a pointed-at button on the {}", place.name),
                    one: button,
                    other: place.colour,
                    smallest: SMALLEST_CHANGE_OF_A_FILL,
                },
                Difference {
                    what: format!("edge of a pointed-at button on the {}", place.name),
                    one: button.blend(colours.controls.edge),
                    other: place.colour,
                    smallest: SMALLEST_CONTRAST_OF_AN_EDGE,
                },
                Difference {
                    what: format!("edge of a pointed-at row on the {}", place.name),
                    one: row.blend(colours.controls.edge),
                    other: place.colour,
                    smallest: SMALLEST_CONTRAST_OF_AN_EDGE,
                },
                Difference {
                    what: format!("fill of a pressed button on the {}", place.name),
                    one: colours.terminal,
                    other: button,
                    smallest: SMALLEST_CHANGE_OF_A_FILL,
                },
                Difference {
                    what: format!("outline of anything pressed on the {}", place.name),
                    one: colours.accent,
                    other: place.colour,
                    smallest: SMALLEST_CONTRAST_OF_AN_EDGE,
                },
            ]
        })
        .collect()
}

fn filled_buttons(colours: &WindowColours) -> Vec<Difference> {
    [
        ("main", colours.controls.main),
        ("dangerous", colours.controls.dangerous),
    ]
    .into_iter()
    .flat_map(|(name, fill)| {
        [
            Difference {
                what: format!("pointed-at {name} button"),
                one: fill.pointed_at,
                other: fill.resting,
                smallest: SMALLEST_CHANGE_OF_A_FILL,
            },
            Difference {
                what: format!("pressed {name} button"),
                one: fill.pressed,
                other: fill.pointed_at,
                smallest: SMALLEST_CHANGE_OF_A_FILL,
            },
        ]
    })
    .collect()
}

fn floating_surfaces(colours: &WindowColours) -> Vec<Difference> {
    let brightest = match colours.ink.l > colours.terminal.l {
        true => colours.ink,
        false => colours.terminal,
    };
    let below = [("terminal", colours.terminal), ("tab bar", colours.tab_bar)];
    below
        .into_iter()
        .flat_map(|(name, below)| {
            [
                Difference {
                    what: format!("floating surface over the {name}"),
                    one: colours.raised,
                    other: below,
                    smallest: SMALLEST_STEP_ABOVE_THE_WINDOW,
                },
                Difference {
                    what: format!("edge of a floating surface over the {name}"),
                    one: colours.raised.blend(colours.floating.edge),
                    other: below,
                    smallest: SMALLEST_CONTRAST_OF_A_FLOATING_EDGE,
                },
                Difference {
                    what: format!("dialog over the dimmed {name}"),
                    one: colours.raised,
                    other: below.blend(colours.floating.veil),
                    smallest: SMALLEST_STEP_ABOVE_A_DIMMED_WINDOW,
                },
            ]
        })
        .chain([Difference {
            what: "brightest colour behind a dialog".into(),
            one: brightest.blend(colours.floating.veil),
            other: brightest,
            smallest: SMALLEST_DIMMING,
        }])
        .collect()
}

#[test]
fn pointing_and_pressing_are_easy_to_see_on_every_surface_in_every_theme() {
    assert_visible_in_every_theme(pointed_at_and_pressed);
}

#[test]
fn coloured_buttons_change_clearly_in_every_theme() {
    assert_visible_in_every_theme(filled_buttons);
}

#[test]
fn floating_surfaces_stand_out_from_the_window_in_every_theme() {
    assert_visible_in_every_theme(floating_surfaces);
}
