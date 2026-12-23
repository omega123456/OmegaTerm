use omegaterm_app::alerts::badge_picture::{PICTURE_SIDE, blue_green_red_alpha};

const CHANNELS: usize = 4;

fn drawn(count: usize) -> Vec<String> {
    blue_green_red_alpha(count)
        .chunks(CHANNELS * PICTURE_SIDE)
        .step_by(CHANNELS)
        .map(|row| {
            row.chunks(CHANNELS)
                .step_by(2)
                .map(sign_of)
                .collect::<String>()
        })
        .collect()
}

fn sign_of(pixel: &[u8]) -> char {
    match pixel {
        [255, 255, 255, 255] => '#',
        [_, _, _, 0] => ' ',
        _ => '.',
    }
}

#[test]
fn the_taskbar_picture_shows_the_count_on_a_disc() {
    let picture = [
        "      ....      ",
        "   ...........  ",
        " ....######.... ",
        ".........##.....",
        ".....######.....",
        " ........##.....",
        " ....######.... ",
        "   ..........   ",
    ];
    assert_eq!(drawn(3), picture);
}

#[test]
fn more_than_nine_show_as_nine_and_a_plus() {
    let many = blue_green_red_alpha(12);

    assert_eq!(many, blue_green_red_alpha(99));
    assert_ne!(many, blue_green_red_alpha(9));
}
