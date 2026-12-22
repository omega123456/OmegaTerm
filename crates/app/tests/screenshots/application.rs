use image::Rgba;
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::ColourPalette;

use crate::support::Screen;

const OPAQUE: u8 = u8::MAX;

#[test]
fn the_first_window_is_filled_with_the_default_background() {
    let background = ColourPalette::default().colour(ColourRole::Background);
    let expected = Rgba([background.red, background.green, background.blue, OPAQUE]);

    let screenshot = Screen::new().show_application();

    assert!(screenshot.pixels().all(|pixel| *pixel == expected));
}
