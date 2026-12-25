use gpui::{App, Bounds, Entity, Pixels, Size};
use image::RgbaImage;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::settings::{Settings, ThemeName};

use crate::sample_window::sample_window;
use crate::support::{
    MAIN_WINDOW_SIZE, Screen, ShownApplication, assert_matches_accepted, part_of,
};

const LIGHT_THEME: ThemeName = ThemeName::Paper;

pub struct Scene {
    pub name: &'static str,
    pub area: Bounds<Pixels>,
    pub settings: Settings,
    pub window_size: Size<Pixels>,
    pub open: fn(Settings, &mut App) -> Entity<Application>,
}

impl Scene {
    pub fn of(name: &'static str, area: Bounds<Pixels>) -> Self {
        Self {
            name,
            area,
            settings: Settings::default(),
            window_size: MAIN_WINDOW_SIZE,
            open: sample_window,
        }
    }

    pub fn assert_matches(&self, after_opening: impl FnOnce(&Entity<Application>, &mut App)) {
        let screenshot = self.screenshot_with(self.settings.clone(), after_opening);
        assert_matches_accepted(self.name, &screenshot);
    }

    pub fn assert_matches_in_both_themes(
        &self,
        after_opening: impl Fn(&Entity<Application>, &mut App),
    ) {
        self.assert_matches(&after_opening);
        let light_settings = self.settings.clone().with_chosen_theme(LIGHT_THEME);
        let screenshot = self.screenshot_with(light_settings, &after_opening);
        assert_matches_accepted(&format!("{}_light", self.name), &screenshot);
    }

    fn screenshot_with(
        &self,
        settings: Settings,
        after_opening: impl FnOnce(&Entity<Application>, &mut App),
    ) -> RgbaImage {
        let mut screen = Screen::new();
        let application = screen.update(|cx| (self.open)(settings, cx));
        let shown = ShownApplication {
            application: application.clone(),
            window_size: self.window_size,
        };
        let whole_window = screen.show_application(shown, |cx| after_opening(&application, cx));
        part_of(&whole_window, self.area)
    }
}
