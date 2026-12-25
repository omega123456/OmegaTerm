use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{env, fs};

use gpui::{
    AnyWindowHandle, App, Bounds, Entity, HeadlessAppContext, InputEvent as _, KeyUpEvent,
    Keystroke, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, PlatformInput, Point, Render,
    Size, TextSystem, Window, px, size,
};
use gpui_platform_apple::AppleTextSystem;
use image::{Rgba, RgbaImage, imageops};
use omegaterm_app::application;
use omegaterm_app::application::state::Application;
use omegaterm_app::bundled_assets::BundledAssets;
use omegaterm_app::main_window::window_content;

const ACCEPT_VARIABLE: &str = "OMEGATERM_ACCEPT_SCREENSHOTS";
const NOTICEABLE_CHANNEL_DIFFERENCE: u8 = 48;
const ALLOWED_PIXELS_PER_THOUSAND: usize = 2;
const THOUSAND: usize = 1000;
pub const USUAL_SCALE_FACTOR: f32 = 2.0;
pub const MAIN_WINDOW_SIZE: Size<Pixels> = size(px(1100.0), px(660.0));

pub struct Screen {
    cx: HeadlessAppContext,
    scale_factor: f32,
}

pub struct ShownApplication {
    pub application: Entity<Application>,
    pub window_size: Size<Pixels>,
}

impl Screen {
    pub fn new() -> Self {
        let text_system = Arc::new(AppleTextSystem::new());
        let mut cx =
            HeadlessAppContext::with_platform(text_system, Arc::new(BundledAssets), || {
                gpui_platform::current_headless_renderer()
            });
        cx.update(|cx| {
            application::prepare(cx);
            cx.set_reduce_motion(true);
        });
        Self {
            cx,
            scale_factor: USUAL_SCALE_FACTOR,
        }
    }

    pub const fn use_scale_factor(&mut self, scale_factor: f32) {
        self.scale_factor = scale_factor;
    }

    pub fn show<View: Render>(
        &mut self,
        window_size: Size<Pixels>,
        build: impl FnOnce(&mut Window, &mut App) -> Entity<View>,
    ) -> RgbaImage {
        let window = self.cx.open_window(window_size, build).unwrap();
        self.cx
            .simulate_window_scale_factor_change(window.into(), self.scale_factor);
        self.capture(window.into())
    }

    pub fn show_main_window(
        &mut self,
        application: &Entity<Application>,
        after_opening: impl FnOnce(&mut App),
    ) -> RgbaImage {
        let shown = ShownApplication {
            application: application.clone(),
            window_size: MAIN_WINDOW_SIZE,
        };
        self.show_application(shown, after_opening)
    }

    pub fn show_application(
        &mut self,
        shown: ShownApplication,
        after_opening: impl FnOnce(&mut App),
    ) -> RgbaImage {
        let window = self
            .cx
            .open_window(shown.window_size, |window, cx| {
                window_content(&shown.application, window, cx)
            })
            .unwrap();
        self.cx.run_until_parked();
        self.cx.update(after_opening);
        self.capture(window.into())
    }

    pub fn text_system(&self) -> &TextSystem {
        self.cx.text_system()
    }

    pub fn update<Answer>(&mut self, change: impl FnOnce(&mut App) -> Answer) -> Answer {
        self.cx.update(change)
    }

    pub fn finish_waiting_work(&self) {
        self.cx.run_until_parked();
    }

    fn capture(&mut self, window: AnyWindowHandle) -> RgbaImage {
        self.cx.run_until_parked();
        self.cx
            .update_window(window, |_, window, _| window.refresh())
            .unwrap();
        self.cx.run_until_parked();
        self.cx.capture_screenshot(window).unwrap()
    }
}

pub fn bring_to_the_front(cx: &mut App) {
    cx.windows()[0]
        .update(cx, |_, window, _| window.activate_window())
        .unwrap();
}

pub fn press_in_window(keys: &'static str, cx: &mut App) {
    let window = cx.windows()[0];
    for key in keys.split(' ') {
        let keystroke = Keystroke::parse(key).unwrap();
        let letting_go = KeyUpEvent {
            keystroke: keystroke.clone(),
        };
        window
            .update(cx, |_, window, cx| {
                window.dispatch_keystroke(keystroke, cx);
                window.dispatch_event(letting_go.to_platform_input(), cx);
            })
            .unwrap();
        window
            .update(cx, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();
    }
}

pub fn point_at(position: Point<Pixels>, cx: &mut App) {
    let movement = MouseMoveEvent {
        position,
        ..MouseMoveEvent::default()
    };
    send_to_window(movement.to_platform_input(), cx);
}

pub fn click_at(position: Point<Pixels>, cx: &mut App) {
    point_at(position, cx);
    let press = MouseDownEvent {
        position,
        click_count: 1,
        ..MouseDownEvent::default()
    };
    send_to_window(press.to_platform_input(), cx);
    let release = MouseUpEvent {
        position,
        click_count: 1,
        ..MouseUpEvent::default()
    };
    send_to_window(release.to_platform_input(), cx);
}

fn send_to_window(event: PlatformInput, cx: &mut App) {
    cx.windows()[0]
        .update(cx, |_, window, cx| {
            window.draw(cx).clear(cx);
            window.dispatch_event(event, cx);
            window.draw(cx).clear(cx);
        })
        .unwrap();
}

pub fn part_of(screenshot: &RgbaImage, area: Bounds<Pixels>) -> RgbaImage {
    let left = device_pixels(area.left());
    let top = device_pixels(area.top());
    let width = device_pixels(area.size.width);
    let height = device_pixels(area.size.height);
    let is_inside = left + width <= screenshot.width() && top + height <= screenshot.height();
    assert!(is_inside, "{area:?} is not inside of the screenshot");
    imageops::crop_imm(screenshot, left, top, width, height).to_image()
}

pub fn device_pixels(length: Pixels) -> u32 {
    let pixels = (length * USUAL_SCALE_FACTOR).round();
    u32::try_from(usize::from(pixels)).unwrap()
}

pub fn assert_matches_accepted(name: &str, screenshot: &RgbaImage) {
    let file_name = format!("{name}.png");
    let accepted_file = repository_file("crates/app/tests/screenshots/accepted").join(&file_name);
    if env::var_os(ACCEPT_VARIABLE).is_some() {
        save(screenshot, &accepted_file);
        return;
    }
    if is_accepted(screenshot, &accepted_file) {
        return;
    }
    let latest_file = repository_file("test-results/screenshots").join(&file_name);
    save(screenshot, &latest_file);
    panic!("{latest_file:?} does not look like {accepted_file:?}");
}

fn is_accepted(screenshot: &RgbaImage, accepted_file: &Path) -> bool {
    let Ok(accepted) = image::open(accepted_file) else {
        return false;
    };
    let accepted = accepted.into_rgba8();
    if accepted == *screenshot {
        return true;
    }
    let allowed_pixels = accepted.pixels().len() * ALLOWED_PIXELS_PER_THOUSAND / THOUSAND;
    accepted.dimensions() == screenshot.dimensions()
        && count_different_pixels(&accepted, screenshot) <= allowed_pixels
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
