use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use gpui::{AsyncApp, HeadlessAppContext};
use gpui_platform_apple::AppleTextSystem;
use omegaterm_app::application;
use omegaterm_app::bundled_assets::BundledAssets;

const TIME_BETWEEN_LOOKS: Duration = Duration::from_micros(50);

pub fn run(measure: impl AsyncFnOnce(&AsyncApp) + 'static) {
    let text_system = Arc::new(AppleTextSystem::new());
    let mut cx = HeadlessAppContext::with_platform(text_system, Arc::new(BundledAssets), || {
        gpui_platform::current_headless_renderer()
    });
    cx.allow_parking();
    let is_finished = Rc::new(Cell::new(false));
    let tells_end = Rc::clone(&is_finished);
    cx.update(|cx| {
        application::prepare(cx);
        cx.spawn(async move |cx| {
            measure(cx).await;
            tells_end.set(true);
        })
        .detach();
    });
    let mut last_look = Instant::now();
    while !is_finished.get() {
        cx.run_until_parked();
        thread::sleep(TIME_BETWEEN_LOOKS);
        let now = Instant::now();
        cx.advance_clock(now - last_look);
        last_look = now;
    }
}
