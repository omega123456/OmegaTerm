use gpui::{FontFeatures, Hsla, rgb};
use omegaterm_app::terminal_pane::cell_colours::cell_colour;
use omegaterm_app::terminal_pane::cell_metrics::terminal_font;
use omegaterm_app::terminal_pane::composition::Composition;
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::ColourPalette;
use omegaterm_engine::contract::settings::LookSettings;
use omegaterm_engine::contract::snapshot::{CellColour, CellWidth};

fn drawn(colour: CellColour) -> Hsla {
    cell_colour(&ColourPalette::default(), colour)
}

#[test]
fn numbered_colours_follow_the_usual_table() {
    let table = [
        (16, 0x00_0000),
        (21, 0x00_00ff),
        (196, 0xff_0000),
        (208, 0xff_8700),
        (231, 0xff_ffff),
        (232, 0x08_0808),
        (255, 0xee_eeee),
    ];
    for (number, hex) in table {
        let expected: Hsla = rgb(hex).into();
        assert_eq!(drawn(CellColour::Indexed(number)), expected, "{number}");
    }
}

#[test]
fn roles_take_their_colour_from_the_palette() {
    let red = ColourPalette::default().colour(ColourRole::Red);

    let expected: Hsla = rgb(red.to_hex()).into();

    assert_eq!(drawn(CellColour::Role(ColourRole::Red)), expected);
}

#[test]
fn a_composition_counts_wide_characters_twice() {
    let composition = Composition::new("a日😀", None).unwrap();

    assert_eq!(composition.length(), 4);
    assert_eq!(composition.columns_before(1), 1);
    assert_eq!(composition.columns_before(2), 3);
    assert_eq!(composition.columns_before(4), 5);
    let widths: Vec<CellWidth> = composition
        .row()
        .cells
        .iter()
        .map(|cell| cell.width)
        .collect();
    assert_eq!(
        widths,
        [
            CellWidth::Single,
            CellWidth::Double,
            CellWidth::CoveredByPrevious,
            CellWidth::Double,
            CellWidth::CoveredByPrevious,
        ]
    );
}

#[test]
fn ligatures_can_be_switched_off() {
    let with_ligatures = LookSettings::default();
    let without_ligatures = LookSettings {
        ligatures: false,
        ..LookSettings::default()
    };

    let features = terminal_font(&without_ligatures).features;

    assert_eq!(features, FontFeatures::disable_ligatures());
    assert_ne!(terminal_font(&with_ligatures).features, features);
}
