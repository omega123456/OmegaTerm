use gpui::{
    Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Point,
    Render, ScrollDelta, ScrollEvent, Styled as _, TestAppContext, VisualTestContext, Window, div,
    point, px, size,
};
use omegaterm_app::application;
use omegaterm_app::application::state::Application;
use omegaterm_app::window::title_bar::title_bar;

use crate::support::sample_application::SampleSetup;

const BUTTONS: [&str; 4] = ["sidebar", "split_right", "split_down", "settings"];
const DISTANCE_FROM_BUTTON: Pixels = px(60.0);

struct SurfaceUnderTitleBar {
    application: Entity<Application>,
    times_reached: usize,
}

impl Render for SurfaceUnderTitleBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .on_scroll(cx.listener(|surface, _, _, _| surface.times_reached += 1))
            .child(title_bar(&self.application, true, cx))
    }
}

struct TitleBarTester<'test> {
    surface: Entity<SurfaceUnderTitleBar>,
    cx: &'test mut VisualTestContext,
}

impl<'test> TitleBarTester<'test> {
    fn open(cx: &'test mut TestAppContext) -> Self {
        cx.update(application::prepare);
        let application = cx.update(|cx| SampleSetup::default().open(cx)).application;
        let window = cx.open_window(size(px(1200.0), px(760.0)), |_, _| SurfaceUnderTitleBar {
            application,
            times_reached: 0,
        });
        let surface = window.root(cx).expect("the window is open");
        let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
        cx.run_until_parked();
        Self { surface, cx }
    }

    fn middle_of(&mut self, button: &'static str) -> Point<Pixels> {
        let place = self.cx.debug_bounds(button);
        place
            .unwrap_or_else(|| panic!("{button} is not on screen"))
            .center()
    }

    fn grabs_window_at(&mut self, position: Point<Pixels>) -> bool {
        let reached_before = self.times_reached();
        self.cx.simulate_event(ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(point(px(0.0), px(1.0))),
            ..ScrollEvent::default()
        });
        self.times_reached() > reached_before
    }

    fn times_reached(&self) -> usize {
        self.surface
            .read_with(self.cx, |surface, _| surface.times_reached)
    }
}

#[gpui::test]
fn the_window_is_not_grabbed_by_the_buttons_of_the_title_bar(cx: &mut TestAppContext) {
    let mut title_bar = TitleBarTester::open(cx);

    for button in BUTTONS {
        let middle = title_bar.middle_of(button);
        assert!(!title_bar.grabs_window_at(middle), "{button}");
    }
}

#[gpui::test]
fn the_window_is_grabbed_by_the_empty_part_of_the_title_bar(cx: &mut TestAppContext) {
    let mut title_bar = TitleBarTester::open(cx);

    let beside_the_buttons =
        title_bar.middle_of("split_right") - point(DISTANCE_FROM_BUTTON, px(0.0));

    assert!(title_bar.grabs_window_at(beside_the_buttons));
}
