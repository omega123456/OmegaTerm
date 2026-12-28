use gpui::Hsla;
use omegaterm_app::appearance::{WindowColours, exact_colour};
use omegaterm_app::panes::focus_mark::FocusMark;
use omegaterm_app::window::search_popup::{ACTIVE_CHIP_TINT, SELECTED_TINT};
use omegaterm_engine::contract::layout::GROUP_COLOURS;
use omegaterm_engine::contract::settings::ThemeName;
use omegaterm_engine::settings::contrast::{READABLE_RATIO, contrast_ratio};

use super::theme_colours::{colours_of, places_of_buttons};

const LEAST_RATIO_OF_A_FOCUS_MARK: f64 = 3.0;

struct Surface {
    name: &'static str,
    background: Hsla,
    drawn_on_it: Vec<(&'static str, Hsla)>,
}

fn texts(colours: &WindowColours) -> Vec<(&'static str, Hsla)> {
    vec![("text", colours.ink), ("quiet text", colours.quiet)]
}

fn marks(colours: &WindowColours) -> Vec<(&'static str, Hsla)> {
    let statuses = colours.statuses;
    vec![
        ("accent", colours.accent),
        ("working", statuses.working),
        ("needs you", statuses.needs_you),
        ("done", statuses.done),
        ("failed", statuses.failed),
    ]
}

fn group_marks(colours: &WindowColours) -> Vec<(&'static str, Hsla)> {
    GROUP_COLOURS
        .into_iter()
        .map(|colour| ("group", colours.group_mark(colour)))
        .collect()
}

fn everything(colours: &WindowColours) -> Vec<(&'static str, Hsla)> {
    [texts(colours), marks(colours), group_marks(colours)].concat()
}

fn surface(
    name: &'static str,
    background: Hsla,
    drawn_on_it: Vec<(&'static str, Hsla)>,
) -> Surface {
    Surface {
        name,
        background,
        drawn_on_it,
    }
}

fn plain_surfaces(colours: &WindowColours) -> [Surface; 4] {
    [
        surface("tab bar", colours.tab_bar, everything(colours)),
        surface("shown row or pop-up", colours.raised, everything(colours)),
        surface(
            "notice strip",
            colours.strip,
            [texts(colours), marks(colours)].concat(),
        ),
        surface("terminal", colours.terminal, everything(colours)),
    ]
}

fn tinted_surfaces(colours: &WindowColours) -> [Surface; 9] {
    let waiting_text = ("needs you", colours.statuses.needs_you);
    let typed_text = ("text", colours.ink);
    [
        surface(
            "pointed-at row",
            colours.tab_bar.blend(colours.hover),
            everything(colours),
        ),
        surface(
            "pointed-at menu item",
            colours.raised.blend(colours.hover),
            texts(colours),
        ),
        surface(
            "selected overview row",
            colours.tab_bar.blend(colours.accent.opacity(SELECTED_TINT)),
            [texts(colours), marks(colours)].concat(),
        ),
        surface(
            "active overview filter",
            colours.tab_bar.blend(colours.ink.opacity(ACTIVE_CHIP_TINT)),
            vec![typed_text, waiting_text],
        ),
        surface(
            "label in a header",
            colours.tab_bar.blend(colours.label),
            vec![typed_text],
        ),
        surface(
            "label in the header of the active pane",
            colours.raised.blend(colours.label),
            vec![typed_text],
        ),
        surface(
            "waiting bar",
            colours.tab_bar.blend(colours.waiting_bar),
            vec![waiting_text],
        ),
        surface(
            "selected text in the tab bar",
            colours.tab_bar.blend(colours.selected_text),
            vec![typed_text],
        ),
        surface(
            "selected text in a field",
            colours.terminal.blend(colours.selected_text),
            vec![typed_text],
        ),
    ]
}

fn pointed_at_buttons(colours: &WindowColours) -> Vec<Surface> {
    places_of_buttons(colours)
        .into_iter()
        .map(|place| {
            let background = place.colour.blend(colours.controls.pointed_at);
            surface(place.name, background, vec![("label", colours.ink)])
        })
        .collect()
}

fn segments(colours: &WindowColours) -> [Surface; 2] {
    let labels = vec![("label", colours.quiet)];
    [
        surface(
            "segmented choice",
            colours.tab_bar.blend(colours.hover),
            labels.clone(),
        ),
        surface(
            "segmented choice in a pop-up",
            colours.raised.blend(colours.hover),
            labels,
        ),
    ]
}

fn filled_surfaces(colours: &WindowColours) -> Vec<Surface> {
    let label = vec![("label", colours.terminal)];
    [
        ("main button", colours.controls.main),
        ("dangerous button", colours.controls.dangerous),
    ]
    .into_iter()
    .flat_map(|(name, fill)| {
        [fill.resting, fill.pointed_at, fill.pressed]
            .map(|colour| surface(name, colour, vec![("label", fill.label)]))
    })
    .chain([
        surface("agent mark", colours.ink, label),
        surface(
            "band of a mark",
            colours.quiet,
            vec![("place", colours.tab_bar)],
        ),
    ])
    .collect()
}

fn hard_to_read(theme: ThemeName) -> Vec<String> {
    let colours = colours_of(theme);
    let surfaces = plain_surfaces(&colours)
        .into_iter()
        .chain(tinted_surfaces(&colours))
        .chain(pointed_at_buttons(&colours))
        .chain(segments(&colours))
        .chain(filled_surfaces(&colours));
    surfaces
        .flat_map(|surface| fainter_than(READABLE_RATIO, &surface))
        .map(|problem| format!("{theme}: {problem}"))
        .collect()
}

fn fainter_than(least_ratio: f64, surface: &Surface) -> Vec<String> {
    let background = exact_colour(surface.background);
    surface
        .drawn_on_it
        .iter()
        .map(|(name, colour)| (name, contrast_ratio(exact_colour(*colour), background)))
        .filter(|(_, ratio)| *ratio < least_ratio)
        .map(|(name, ratio)| format!("{name} on {} has {ratio:.2}", surface.name))
        .collect()
}

#[test]
fn everything_the_window_draws_is_readable_on_every_surface_in_every_theme() {
    let problems: Vec<String> = ThemeName::ALL
        .iter()
        .flat_map(|theme| hard_to_read(*theme))
        .collect();

    assert!(problems.is_empty(), "{problems:#?}");
}

fn faint_focus_marks(theme: ThemeName) -> Vec<String> {
    let colours = colours_of(theme);
    let marks = [FocusMark::WindowInFront, FocusMark::WindowInBackground];
    let drawn_marks = marks
        .map(|mark| ("focus mark", mark.colour(&colours)))
        .to_vec();
    let neighbours = [
        surface("lifted header", colours.raised, drawn_marks.clone()),
        surface("tab bar", colours.tab_bar, drawn_marks.clone()),
        surface("divider", colours.see_through.divider, drawn_marks),
    ];
    neighbours
        .iter()
        .flat_map(|neighbour| fainter_than(LEAST_RATIO_OF_A_FOCUS_MARK, neighbour))
        .map(|problem| format!("{theme}: {problem}"))
        .collect()
}

#[test]
fn the_mark_of_the_active_pane_stands_out_from_everything_beside_it_in_every_theme() {
    let problems: Vec<String> = ThemeName::ALL
        .iter()
        .flat_map(|theme| faint_focus_marks(*theme))
        .collect();

    assert!(problems.is_empty(), "{problems:#?}");
}
