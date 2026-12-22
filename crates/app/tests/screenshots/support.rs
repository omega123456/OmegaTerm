use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{env, fs};

use gpui::{AnyWindowHandle, App, Entity, HeadlessAppContext, Pixels, Render, Size, Window};
use gpui_platform_apple::AppleTextSystem;
use image::{Rgba, RgbaImage};
use omegaterm_app::application;
use omegaterm_app::bundled_assets::BundledAssets;

const ACCEPT_VARIABLE: &str = "OMEGATERM_ACCEPT_SCREENSHOTS";
const NOTICEABLE_CHANNEL_DIFFERENCE: u8 = 48;
const ALLOWED_PIXELS_PER_THOUSAND: usize = 2;
const THOUSAND: usize = 1000;

pub struct Screen {
    cx: HeadlessAppContext,
}

impl Screen {
    pub fn new() -> Self {
        let text_system = Arc::new(AppleTextSystem::new());
        let mut cx =
            HeadlessAppContext::with_platform(text_system, Arc::new(BundledAssets), || {
                gpui_platform::current_headless_renderer()
            });
        cx.update(application::prepare);
        Self { cx }
    }

    pub fn show<View: Render>(
        &mut self,
        window_size: Size<Pixels>,
        build: impl FnOnce(&mut Window, &mut App) -> Entity<View>,
    ) -> RgbaImage {
        let window = self.cx.open_window(window_size, build).unwrap();
        self.capture(window.into())
    }

    pub fn show_application(&mut self) -> RgbaImage {
        let opening = self.cx.update(application::open_window);
        self.cx.run_until_parked();
        let window = self.cx.update(|cx| cx.windows()[0]);
        drop(opening);
        self.capture(window)
    }

    fn capture(&mut self, window: AnyWindowHandle) -> RgbaImage {
        self.cx.run_until_parked();
        self.cx.capture_screenshot(window).unwrap()
    }
}

pub fn assert_matches_accepted(name: &str, screenshot: &RgbaImage) {
    let file_name = format!("{name}.png");
    let accepted_file = repository_file("crates/app/tests/screenshots/accepted").join(&file_name);
    if env::var_os(ACCEPT_VARIABLE).is_some() {
        save(screenshot, &accepted_file);
        return;
    }
    let latest_file = repository_file("test-results/screenshots").join(&file_name);
    save(screenshot, &latest_file);
    let accepted = image::open(&accepted_file).unwrap().into_rgba8();
    assert_eq!(accepted.dimensions(), screenshot.dimensions());
    let different_pixels = count_different_pixels(&accepted, screenshot);
    let allowed_pixels = accepted.pixels().len() * ALLOWED_PIXELS_PER_THOUSAND / THOUSAND;
    assert!(
        different_pixels <= allowed_pixels,
        "{different_pixels} pixels differ from {accepted_file:?}, compare it with {latest_file:?}"
    );
}

fn repository_file(relative_path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative_path)
}

fn save(screenshot: &RgbaImage, file: &Path) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    screenshot.save(file).unwrap();
}

fn count_different_pixels(accepted: &RgbaImage, screenshot: &RgbaImage) -> usize {
    accepted
        .pixels()
        .zip(screenshot.pixels())
        .filter(|(before, after)| is_noticeably_different(before, after))
        .count()
}

fn is_noticeably_different(before: &Rgba<u8>, after: &Rgba<u8>) -> bool {
    before
        .0
        .iter()
        .zip(after.0)
        .any(|(before, after)| before.abs_diff(after) > NOTICEABLE_CHANNEL_DIFFERENCE)
}
