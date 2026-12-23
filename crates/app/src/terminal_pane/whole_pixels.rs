use std::sync::Arc;

use gpui::{LineLayout, Pixels, ShapedGlyph, ShapedGlyphs, ShapedLine, ShapedRun, px};
use omegaterm_engine::contract::shells::Platform;

const DRIFT_THAT_GPUI_LEAVES: Pixels = px(1.0);

const fn letters_start_on_device_pixels() -> bool {
    matches!(Platform::current(), Platform::Mac)
}

pub fn on_device_pixels(length: Pixels, scale_factor: f32) -> Pixels {
    px((length.as_f32() * scale_factor).round() / scale_factor)
}

pub fn letter_start(length: Pixels, scale_factor: f32) -> Pixels {
    if !letters_start_on_device_pixels() {
        return length;
    }
    on_device_pixels(length, scale_factor)
}

pub fn letters_in_their_cells(mut line: ShapedLine, cell_width: Pixels) -> ShapedLine {
    if !letters_start_on_device_pixels() {
        return line;
    }
    let layout: &mut Arc<LineLayout> = &mut line;
    *layout = Arc::new(LineLayout {
        font_size: layout.font_size,
        width: layout.width,
        ascent: layout.ascent,
        descent: layout.descent,
        runs: runs_in_their_cells(&layout.runs, cell_width),
        len: layout.len,
    });
    line
}

fn runs_in_their_cells(runs: &[ShapedRun], cell_width: Pixels) -> Vec<ShapedRun> {
    runs.iter()
        .map(|run| {
            let glyphs = run
                .glyphs
                .iter()
                .map(|glyph| glyph_in_its_cell(glyph.clone(), cell_width))
                .collect();
            ShapedRun {
                font_id: run.font_id,
                glyphs: ShapedGlyphs::from_vec(glyphs),
            }
        })
        .collect()
}

fn glyph_in_its_cell(mut glyph: ShapedGlyph, cell_width: Pixels) -> ShapedGlyph {
    let nearest_cell = cell_width * (glyph.position.x / cell_width).round();
    let drift = (glyph.position.x - nearest_cell).abs();
    if drift <= DRIFT_THAT_GPUI_LEAVES {
        glyph.position.x = nearest_cell;
    }
    glyph
}
