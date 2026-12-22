use alacritty_terminal::vte::ansi::Rgb;
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::{Colour, ColourPalette};
use omegaterm_engine::terminal::colour_marks::{mark_of, numbered_colour, role_marked_by};

fn rgb(colour: Colour) -> Rgb {
    Rgb {
        r: colour.red,
        g: colour.green,
        b: colour.blue,
    }
}

#[test]
fn every_role_is_found_again_by_its_mark() {
    for role in ColourRole::ALL {
        assert_eq!(role_marked_by(rgb(mark_of(*role))), Some(*role));
    }
}

#[test]
fn other_colours_have_no_role() {
    for hex in [
        0x0000_0000,
        0x00ff_ffff,
        0x0039_c754,
        0x0039_c7ff,
        0x0039_c855,
    ] {
        assert_eq!(role_marked_by(rgb(Colour::from_hex(hex))), None);
    }
}

#[test]
fn numbered_colours_follow_the_usual_256_colours() {
    let palette = ColourPalette::default();
    let expected = [
        (1, palette.colour(ColourRole::Red)),
        (16, Colour::from_hex(0x0000_0000)),
        (21, Colour::from_hex(0x0000_00ff)),
        (110, Colour::from_hex(0x0087_afd7)),
        (231, Colour::from_hex(0x00ff_ffff)),
        (232, Colour::from_hex(0x0008_0808)),
        (255, Colour::from_hex(0x00ee_eeee)),
    ];
    for (number, colour) in expected {
        assert_eq!(numbered_colour(number, &palette), colour, "{number}");
    }
}
