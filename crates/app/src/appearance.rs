mod control_colours;
mod kit_theme;
mod letter_weight;
mod system_look;
mod window_colours;

use gpui::{App, Hsla, Rgba, Window, WindowBackgroundAppearance, px};
use omegaterm_engine::contract::colours::{Colour, ColourChanges, ColourPalette};
use omegaterm_engine::contract::settings::{Settings, ThemeName};
use omegaterm_engine::settings::themes::palette_with_changes;

use crate::app_zoom::AppZoom;
use crate::window::system_buttons::centre_system_buttons;

pub use control_colours::{ControlColours, FilledColours, FloatingColours};
pub use letter_weight::keep_letters_as_thin_as_designed;
pub use system_look::{SystemLook, follow_reduced_motion};
pub use window_colours::WindowColours;

const FULL_OPACITY: u8 = 100;

#[derive(Clone, Debug, PartialEq)]
pub struct Appearance {
    palette: ColourPalette,
    colours: WindowColours,
    opacity: Opacity,
    zoom: AppZoom,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Opacity {
    percentage: u8,
    blurs_behind: bool,
}

impl Appearance {
    pub fn new(settings: &Settings, system: SystemLook) -> Self {
        let palette = palette_with_changes(theme_in_use(settings, system), [&settings.colors]);
        let opacity = Opacity {
            percentage: settings.look.opacity,
            blurs_behind: settings.look.blur,
        };
        Self {
            colours: WindowColours::new(&palette, opacity.share()),
            palette,
            opacity,
            zoom: AppZoom::of(&settings.look),
        }
    }

    pub const fn palette(&self) -> &ColourPalette {
        &self.palette
    }

    pub const fn colours(&self) -> &WindowColours {
        &self.colours
    }

    pub fn palette_with<'changes>(
        &self,
        changes: impl IntoIterator<Item = &'changes ColourChanges>,
    ) -> ColourPalette {
        changes
            .into_iter()
            .map(|changes| {
                changes
                    .iter()
                    .filter(|(role, _)| !role.belongs_to_whole_window())
                    .map(|(role, colour)| (*role, *colour))
                    .collect::<ColourChanges>()
            })
            .fold(self.palette.clone(), |palette, changes| {
                palette.with_changes(&changes)
            })
    }

    pub fn colours_for(&self, palette: &ColourPalette) -> WindowColours {
        WindowColours::new(palette, self.opacity.share())
    }

    pub const fn window_background(&self) -> WindowBackgroundAppearance {
        self.opacity.window_background()
    }

    pub fn apply(&self, window: &mut Window, cx: &mut App) {
        window.set_background_appearance(self.window_background());
        kit_theme::use_colours(&self.colours, cx);
        kit_theme::use_zoom(self.zoom, cx);
        self.enlarge_window_content(window);
        window.refresh();
    }

    fn enlarge_window_content(&self, window: &mut Window) {
        window.set_rem_size(self.zoom.rem_size());
        centre_system_buttons(self.zoom, window);
    }
}

pub fn exact_colour(shown: Hsla) -> Colour {
    let rgba = Rgba::from(shown);
    Colour {
        red: channel(rgba.r),
        green: channel(rgba.g),
        blue: channel(rgba.b),
    }
}

fn channel(share: f32) -> u8 {
    let level = px((share * f32::from(u8::MAX)).round());
    u8::try_from(usize::from(level)).unwrap_or(u8::MAX)
}

pub fn theme_in_use(settings: &Settings, system: SystemLook) -> ThemeName {
    if !settings.look.follow_system {
        return settings.look.theme;
    }
    if system.is_dark {
        return ThemeName::DARK_SYSTEM;
    }
    ThemeName::LIGHT_SYSTEM
}

impl Opacity {
    fn share(self) -> f32 {
        f32::from(self.percentage) / f32::from(FULL_OPACITY)
    }

    const fn window_background(self) -> WindowBackgroundAppearance {
        if self.percentage >= FULL_OPACITY {
            return WindowBackgroundAppearance::Opaque;
        }
        if self.blurs_behind {
            return WindowBackgroundAppearance::Blurred;
        }
        WindowBackgroundAppearance::Transparent
    }
}
