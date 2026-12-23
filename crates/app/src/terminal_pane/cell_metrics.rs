use gpui::{Font, FontFeatures, Pixels, Window, font, px, underline_y_offset};
use omegaterm_engine::contract::settings::LookSettings;

use crate::app_zoom::AppZoom;

const WIDTH_CHARACTER: char = '0';
const WIDTH_WITHOUT_FONT: f32 = 0.6;
const STROKE_SHARE_OF_FONT_SIZE: f32 = 0.08;
const HALF: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellMetrics {
    pub width: Pixels,
    pub height: Pixels,
    pub font_size: Pixels,
    pub stroke: Pixels,
    pub underline_top: Pixels,
    pub strikethrough_top: Pixels,
}

impl CellMetrics {
    pub fn measure(look: &LookSettings, window: &Window) -> Self {
        let font_size = AppZoom::of(look).enlarge(Pixels::from(look.font_size));
        let scale_factor = window.scale_factor();
        let height = on_device_pixels(font_size * line_height(look), scale_factor);
        let text_system = window.text_system();
        let font = text_system.resolve_font(&terminal_font(look));
        let ascent = text_system.ascent(font, font_size);
        let descent = text_system.descent(font, font_size).abs();
        let width = text_system
            .advance(font, font_size, WIDTH_CHARACTER)
            .map_or(font_size * WIDTH_WITHOUT_FONT, |advance| advance.width);
        let baseline = (height - ascent - descent) * HALF + ascent;
        let middle_of_letters = text_system.x_height(font, font_size) * HALF;
        Self {
            width,
            height,
            font_size,
            stroke: light_stroke(font_size, scale_factor),
            underline_top: on_device_pixels(
                underline_y_offset(height, ascent, descent),
                scale_factor,
            ),
            strikethrough_top: on_device_pixels(baseline - middle_of_letters, scale_factor),
        }
    }
}

fn light_stroke(font_size: Pixels, scale_factor: f32) -> Pixels {
    let one_device_pixel = px(1.0 / scale_factor);
    on_device_pixels(font_size * STROKE_SHARE_OF_FONT_SIZE, scale_factor).max(one_device_pixel)
}

fn line_height(look: &LookSettings) -> f32 {
    Pixels::from(look.line_height).as_f32()
}

pub fn on_device_pixels(length: Pixels, scale_factor: f32) -> Pixels {
    px((length.as_f32() * scale_factor).round() / scale_factor)
}

pub fn terminal_font(look: &LookSettings) -> Font {
    let font = font(look.font_family.clone());
    if look.ligatures {
        return font;
    }
    Font {
        features: FontFeatures::disable_ligatures(),
        ..font
    }
}
