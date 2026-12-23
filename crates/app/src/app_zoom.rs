use gpui::{Pixels, Rems, Window, px, rems};
use omegaterm_engine::contract::settings::LookSettings;

const REM_WITHOUT_ZOOM: f32 = 16.0;
const FULL_PERCENTAGE: f32 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AppZoom {
    share: f32,
}

impl AppZoom {
    pub fn of(look: &LookSettings) -> Self {
        Self {
            share: f32::from(look.app_zoom) / FULL_PERCENTAGE,
        }
    }

    pub fn rem_size(self) -> Pixels {
        self.enlarge(px(REM_WITHOUT_ZOOM))
    }

    pub fn enlarge(self, length: Pixels) -> Pixels {
        length * self.share
    }

    pub fn length_without_zoom(self, length: Pixels) -> Pixels {
        length / self.share
    }
}

pub const fn sized(length: f32) -> Rems {
    rems(length / REM_WITHOUT_ZOOM)
}

pub fn drawn_length(length: f32, window: &Window) -> Pixels {
    sized(length).to_pixels(window.rem_size())
}
