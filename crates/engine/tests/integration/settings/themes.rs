use std::collections::BTreeMap;

use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourChanges, ColourPalette};
use omegaterm_engine::contract::settings::ThemeName;
use omegaterm_engine::settings::themes::{palette_with_changes, theme_palette};

type ApprovedColours = BTreeMap<String, BTreeMap<String, Colour>>;

const APPROVED_COLOURS: &str = include_str!("approved_theme_colours.toml");

fn colours_of(palette: &ColourPalette) -> BTreeMap<String, Colour> {
    ColourRole::ALL
        .iter()
        .map(|role| (role.name().into(), palette.colour(*role)))
        .collect()
}

#[test]
fn every_theme_has_exactly_the_approved_colours() {
    let approved: ApprovedColours = toml_edit::de::from_str(APPROVED_COLOURS).unwrap();

    assert_eq!(approved.len(), ThemeName::ALL.len());
    for theme in ThemeName::ALL {
        assert_eq!(
            colours_of(&theme_palette(*theme)),
            approved[theme.name()],
            "{theme}"
        );
    }
}

#[test]
fn narrower_changes_win_over_wider_ones() {
    let everywhere = ColourChanges::from([
        (ColourRole::Red, Colour::from_hex(0x000001)),
        (ColourRole::Green, Colour::from_hex(0x000001)),
        (ColourRole::Blue, Colour::from_hex(0x000001)),
    ]);
    let group = ColourChanges::from([
        (ColourRole::Green, Colour::from_hex(0x000002)),
        (ColourRole::Blue, Colour::from_hex(0x000002)),
    ]);
    let tab = ColourChanges::from([(ColourRole::Blue, Colour::from_hex(0x000003))]);

    let palette = palette_with_changes(ThemeName::Nord, [&everywhere, &group, &tab]);

    assert_eq!(palette.colour(ColourRole::Red).to_hex(), 1);
    assert_eq!(palette.colour(ColourRole::Green).to_hex(), 2);
    assert_eq!(palette.colour(ColourRole::Blue).to_hex(), 3);
    assert_eq!(
        palette.colour(ColourRole::Cyan),
        theme_palette(ThemeName::Nord).colour(ColourRole::Cyan)
    );
}
