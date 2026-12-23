use std::collections::BTreeSet;

use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourChanges};
use omegaterm_engine::contract::settings::ThemeName;
use omegaterm_engine::settings::contrast::{READABLE_RATIO, contrast_ratio, nearest_readable};
use omegaterm_engine::settings::themes::theme_palette;
use proptest::prelude::{Strategy, any, prop_assert, proptest};

use super::support::has_same_number;

const HARD_TO_READ_EVERYWHERE: [ColourRole; 2] = [ColourRole::Black, ColourRole::BrightBlack];
const HARD_TO_READ_IN_GRUVBOX_AND_NORD: [ColourRole; 5] = [
    ColourRole::Red,
    ColourRole::FishColorError,
    ColourRole::FishColorCwdRoot,
    ColourRole::FishColorStatus,
    ColourRole::FishPagerColorSelectedPrefix,
];
const HARD_TO_READ_IN_NORD: [ColourRole; 5] = [
    ColourRole::Magenta,
    ColourRole::BrightRed,
    ColourRole::FishColorOption,
    ColourRole::FishColorKeyword,
    ColourRole::FishColorEscape,
];

fn listed_exceptions(theme: ThemeName) -> BTreeSet<ColourRole> {
    let more: &[&[ColourRole]] = match theme {
        ThemeName::Gruvbox => &[&HARD_TO_READ_IN_GRUVBOX_AND_NORD],
        ThemeName::Nord => &[&HARD_TO_READ_IN_GRUVBOX_AND_NORD, &HARD_TO_READ_IN_NORD],
        ThemeName::TokyoNight
        | ThemeName::Mocha
        | ThemeName::Graphite
        | ThemeName::Paper
        | ThemeName::HighContrast => &[],
    };
    HARD_TO_READ_EVERYWHERE
        .into_iter()
        .chain(more.concat())
        .collect()
}

fn hard_to_read_roles(theme: ThemeName) -> BTreeSet<ColourRole> {
    let palette = theme_palette(theme);
    ColourRole::ALL
        .iter()
        .copied()
        .filter(|role| palette.contrast_of(*role) < READABLE_RATIO)
        .collect()
}

fn any_colour() -> impl Strategy<Value = Colour> {
    any::<[u8; 3]>().prop_map(|[red, green, blue]| Colour { red, green, blue })
}

#[test]
fn exactly_the_listed_colours_are_hard_to_read() {
    for theme in ThemeName::ALL {
        assert_eq!(
            hard_to_read_roles(*theme),
            listed_exceptions(*theme),
            "{theme}"
        );
    }
}

#[test]
fn fixing_a_hard_to_read_colour_of_any_theme_makes_it_readable() {
    for theme in ThemeName::ALL {
        for role in hard_to_read_roles(*theme) {
            let palette = theme_palette(*theme);
            assert!(!palette.is_readable(role));
            let fixed = ColourChanges::from([(role, palette.readable_colour_for(role))]);
            assert!(palette.with_changes(&fixed).is_readable(role), "{role}");
        }
    }
}

#[test]
fn a_readable_colour_is_not_changed_by_a_fix() {
    let palette = theme_palette(ThemeName::Paper);

    assert_eq!(
        palette.readable_colour_for(ColourRole::Red),
        palette.colour(ColourRole::Red)
    );
}

#[test]
fn contrast_is_measured_from_one_to_twenty_one() {
    let black = Colour::from_hex(0x000000);
    let white = Colour::from_hex(0xffffff);

    assert!(has_same_number(contrast_ratio(black, black), 1.0));
    assert!(has_same_number(contrast_ratio(black, white).round(), 21.0));
    assert!(has_same_number(
        contrast_ratio(black, white),
        contrast_ratio(white, black)
    ));
}

proptest! {
    #[test]
    fn any_colour_can_be_made_readable_on_any_other(
        colour in any_colour(),
        compared in any_colour(),
    ) {
        let fixed = nearest_readable(colour, compared);
        prop_assert!(contrast_ratio(fixed, compared) >= READABLE_RATIO);
    }
}
