use gpui::{FontWeight, Pixels, Rems, TextStyle, Window};

use crate::app_zoom::sized;

use super::controls::SMALL_TEXT_SIZE;

#[derive(Clone, Copy, Debug)]
pub struct LetterLook {
    pub size: Rems,
    pub weight: FontWeight,
}

impl LetterLook {
    pub const fn small(weight: FontWeight) -> Self {
        Self {
            size: sized(SMALL_TEXT_SIZE),
            weight,
        }
    }

    pub fn width_of(self, text: &str, window: &Window) -> Pixels {
        let style = TextStyle {
            font_weight: self.weight,
            ..window.text_style()
        };
        let size = self.size.to_pixels(window.rem_size());
        window
            .text_system()
            .layout_line(text, size, &[style.to_run(text.len())], None)
            .width
            .ceil()
    }
}
