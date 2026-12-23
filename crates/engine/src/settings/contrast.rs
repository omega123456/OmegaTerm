use crate::contract::colours::Colour;

pub const READABLE_RATIO: f64 = 4.5;

const BLACK: Colour = Colour::from_hex(0x000000);
const WHITE: Colour = Colour::from_hex(0xffffff);
const RED_WEIGHT: f64 = 0.2126;
const GREEN_WEIGHT: f64 = 0.7152;
const BLUE_WEIGHT: f64 = 0.0722;
const FLARE: f64 = 0.05;
const DARK_LUMINANCE_LIMIT: f64 = 0.18;
const WHOLE_IN_THOUSANDTHS: u32 = 1000;
const MIX_STEP_IN_THOUSANDTHS: usize = 25;

pub fn contrast_ratio(one: Colour, other: Colour) -> f64 {
    let one = luminance(one);
    let other = luminance(other);
    (one.max(other) + FLARE) / (one.min(other) + FLARE)
}

pub fn is_readable_on(colour: Colour, compared: Colour) -> bool {
    contrast_ratio(colour, compared) >= READABLE_RATIO
}

pub fn is_dark(colour: Colour) -> bool {
    luminance(colour) < DARK_LUMINANCE_LIMIT
}

pub fn nearest_readable(colour: Colour, compared: Colour) -> Colour {
    let destination = furthest_from(compared);
    (0..=WHOLE_IN_THOUSANDTHS)
        .step_by(MIX_STEP_IN_THOUSANDTHS)
        .map(|thousandths| mix(colour, destination, thousandths))
        .find(|candidate| is_readable_on(*candidate, compared))
        .unwrap_or(destination)
}

pub fn furthest_from(compared: Colour) -> Colour {
    if is_dark(compared) {
        return WHITE;
    }
    BLACK
}

pub fn mix(from: Colour, to: Colour, thousandths: u32) -> Colour {
    Colour {
        red: mix_channel(from.red, to.red, thousandths),
        green: mix_channel(from.green, to.green, thousandths),
        blue: mix_channel(from.blue, to.blue, thousandths),
    }
}

fn mix_channel(from: u8, to: u8, thousandths: u32) -> u8 {
    let kept = u32::from(from) * (WHOLE_IN_THOUSANDTHS - thousandths);
    let added = u32::from(to) * thousandths;
    let rounded = (kept + added + WHOLE_IN_THOUSANDTHS / 2) / WHOLE_IN_THOUSANDTHS;
    u8::try_from(rounded).unwrap_or(u8::MAX)
}

fn luminance(colour: Colour) -> f64 {
    RED_WEIGHT * linear_channel(colour.red)
        + GREEN_WEIGHT * linear_channel(colour.green)
        + BLUE_WEIGHT * linear_channel(colour.blue)
}

fn linear_channel(channel: u8) -> f64 {
    const LINEAR_LIMIT: f64 = 0.04045;
    const LINEAR_DIVISOR: f64 = 12.92;
    const CURVE_OFFSET: f64 = 0.055;
    const CURVE_POWER: f64 = 2.4;

    let share = f64::from(channel) / f64::from(u8::MAX);
    if share <= LINEAR_LIMIT {
        return share / LINEAR_DIVISOR;
    }
    ((share + CURVE_OFFSET) / (1.0 + CURVE_OFFSET)).powf(CURVE_POWER)
}
