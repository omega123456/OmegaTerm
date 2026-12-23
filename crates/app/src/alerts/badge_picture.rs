pub const PICTURE_SIDE: usize = 32;
const CHANNELS: usize = 4;
const LARGEST_SHOWN_COUNT: usize = 9;
const DOT_SIZE: usize = 4;
const DIGIT_COLUMNS: usize = 3;
const DIGIT_ROWS: usize = 5;
const TOP: usize = 6;
const GAP_BETWEEN_SIGNS: usize = 2;
const DISC: [u8; CHANNELS] = [0x3c, 0x3a, 0xd6, 0xff];
const INK: [u8; CHANNELS] = [0xff, 0xff, 0xff, 0xff];
const NOTHING: [u8; CHANNELS] = [0; CHANNELS];
const PLUS: [&str; DIGIT_ROWS] = ["   ", " # ", "###", " # ", "   "];
const DIGITS: [[&str; DIGIT_ROWS]; 10] = [
    ["###", "# #", "# #", "# #", "###"],
    [" # ", "## ", " # ", " # ", "###"],
    ["###", "  #", "###", "#  ", "###"],
    ["###", "  #", "###", "  #", "###"],
    ["# #", "# #", "###", "  #", "  #"],
    ["###", "#  ", "###", "  #", "###"],
    ["###", "#  ", "###", "# #", "###"],
    ["###", "  #", "  #", "  #", "  #"],
    ["###", "# #", "###", "# #", "###"],
    ["###", "# #", "###", "  #", "###"],
];

struct Place {
    column: usize,
    row: usize,
}

pub fn blue_green_red_alpha(count: usize) -> Vec<u8> {
    let signs = signs_for(count);
    (0..PICTURE_SIDE * PICTURE_SIDE)
        .map(|position| Place {
            column: position % PICTURE_SIDE,
            row: position / PICTURE_SIDE,
        })
        .flat_map(|place| colour_at(&place, &signs))
        .collect()
}

fn signs_for(count: usize) -> Vec<[&'static str; DIGIT_ROWS]> {
    let digit = DIGITS[count.min(LARGEST_SHOWN_COUNT)];
    if count > LARGEST_SHOWN_COUNT {
        return vec![digit, PLUS];
    }
    vec![digit]
}

fn colour_at(place: &Place, signs: &[[&str; DIGIT_ROWS]]) -> [u8; CHANNELS] {
    if is_ink(place, signs) {
        return INK;
    }
    if is_on_disc(place) {
        return DISC;
    }
    NOTHING
}

const fn is_on_disc(place: &Place) -> bool {
    let across = halves_from_middle(place.column);
    let down = halves_from_middle(place.row);
    across * across + down * down <= PICTURE_SIDE * PICTURE_SIDE
}

const fn halves_from_middle(position: usize) -> usize {
    (2 * position + 1).abs_diff(PICTURE_SIDE)
}

fn is_ink(place: &Place, signs: &[[&str; DIGIT_ROWS]]) -> bool {
    let sign_width = DIGIT_COLUMNS * DOT_SIZE;
    let whole_width = signs.len() * (sign_width + GAP_BETWEEN_SIGNS) - GAP_BETWEEN_SIGNS;
    let left = (PICTURE_SIDE - whole_width) / 2;
    signs.iter().enumerate().any(|(position, sign)| {
        let sign_left = left + position * (sign_width + GAP_BETWEEN_SIGNS);
        has_dot_at(place, sign_left, sign)
    })
}

fn has_dot_at(place: &Place, left: usize, sign: &[&str; DIGIT_ROWS]) -> bool {
    let column = place
        .column
        .checked_sub(left)
        .map(|across| across / DOT_SIZE);
    let row = place.row.checked_sub(TOP).map(|down| down / DOT_SIZE);
    let (Some(column), Some(row)) = (column, row) else {
        return false;
    };
    let line = sign.get(row).copied().unwrap_or_default();
    line.as_bytes().get(column) == Some(&b'#')
}
