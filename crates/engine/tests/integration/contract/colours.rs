use std::collections::BTreeSet;

use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourChanges, ColourPalette, UnreadableColour};

const ROLE_COUNT: usize = 64;
const FISH_ROLE_COUNT: usize = 37;

#[test]
fn there_are_sixty_four_roles_and_thirty_seven_belong_to_fish() {
    let names: BTreeSet<&str> = ColourRole::ALL.iter().map(|role| role.name()).collect();
    let fish_name_count = names
        .iter()
        .filter(|name| name.starts_with("fish_"))
        .count();

    assert_eq!(names.len(), ROLE_COUNT);
    assert_eq!(fish_name_count, FISH_ROLE_COUNT);
}

#[test]
fn roles_are_found_by_the_names_used_in_the_settings_file() {
    for role in ColourRole::ALL {
        assert_eq!(ColourRole::from_name(role.name()), Some(*role));
    }
    assert_eq!(ColourRole::from_name("fish_color_comand"), None);
}

#[test]
fn the_default_palette_is_tokyo_night() {
    let palette = ColourPalette::default();
    let shown = |role| palette.colour(role).to_string();

    assert_eq!(shown(ColourRole::Background), "#1a1b26");
    assert_eq!(shown(ColourRole::Foreground), "#c0caf5");
    assert_eq!(shown(ColourRole::Black), "#44475a");
    assert_eq!(shown(ColourRole::FishColorCommand), "#7dcfff");
    assert_eq!(
        shown(ColourRole::FishPagerColorSelectedBackground),
        "#2e3c64"
    );
    assert_eq!(shown(ColourRole::TabBar), "#222430");
    assert_eq!(shown(ColourRole::QuietText), "#9ba3ca");
}

#[test]
fn changed_colours_replace_only_their_own_roles() {
    let changes = ColourChanges::from([(ColourRole::Cursor, Colour::from_hex(0xff0000))]);
    let palette = ColourPalette::default().with_changes(&changes);

    assert_eq!(
        palette.colour(ColourRole::Cursor),
        Colour::from_hex(0xff0000)
    );
    assert_eq!(
        palette.colour(ColourRole::Accent),
        ColourPalette::default().colour(ColourRole::Accent)
    );
}

#[test]
fn colours_are_read_and_written_as_six_hex_digits() {
    let colour: Colour = "#7DcfFf".parse().unwrap();

    assert_eq!(colour, Colour::from_hex(0x7dcfff));
    assert_eq!(colour.to_string(), "#7dcfff");
    assert_eq!(serde_json::to_string(&colour).unwrap(), "\"#7dcfff\"");
    assert_eq!(
        serde_json::from_str::<Colour>("\"#7dcfff\"").unwrap(),
        colour
    );
}

#[test]
fn unreadable_colours_are_refused() {
    for text in ["", "7dcfff", "#7dcff", "#7dcfffa", "#+dcfff", "#ééé", "red"] {
        assert_eq!(text.parse::<Colour>(), Err(UnreadableColour(text.into())));
    }
}

#[test]
fn typed_colours_need_no_hash_and_may_be_short() {
    let soft_blue = Some(Colour::from_hex(0xc0caf5));
    for text in ["#c0caf5", "c0caf5", "C0CAF5", " #c0caf5 "] {
        assert_eq!(Colour::from_typed_text(text), soft_blue, "{text}");
    }
    for text in ["#abc", "abc", "ABC"] {
        let doubled = Some(Colour::from_hex(0xaabbcc));
        assert_eq!(Colour::from_typed_text(text), doubled, "{text}");
    }
}

#[test]
fn other_typed_text_is_no_colour() {
    for text in [
        "",
        "#",
        "blue",
        "#ab",
        "#abcd",
        "##abc",
        "#c0caf5ff",
        "ééé",
        "+ab",
    ] {
        assert_eq!(Colour::from_typed_text(text), None, "{text}");
    }
}
