use gpui::{Pixels, Point, ScrollDelta, ScrollEvent, TestAppContext, point, px, size};
use omegaterm_app::application::state::Application;
use omegaterm_app::window::list_wheel::distance_of_mac_notches;
use omegaterm_engine::contract::notices::NoticeKind;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::requests::{PaneRequest, Request, ScrollMove};
use omegaterm_engine::contract::shells::Platform;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{notice_event, running_event};
use crate::support::window_tester::WindowTester;

const SLOW_NOTCH_ON_A_MAC: f32 = 0.1;
const USUAL_NOTCH_ON_WINDOWS: f32 = 3.0;
const LINES_FOR_A_NOTCH: f32 = 3.0;
const LINE_OF_THE_WINDOW: f32 = 13.0 * 1.375;
const SMALLEST_DIFFERENCE: f32 = 1.0;
const MORE_THAN_FIT: usize = 40;
const WIDTH: f32 = 900.0;
const LOW_HEIGHT: f32 = 240.0;

const SETTINGS: ScrolledList<'_> = ScrolledList {
    pointed_at: "settings-panel",
    row: "Check for updates",
};

struct ScrolledList<'list> {
    pointed_at: &'list str,
    row: &'list str,
}

const fn list_around(row: &str) -> ScrolledList<'_> {
    ScrolledList {
        pointed_at: row,
        row,
    }
}

fn window_on(platform: Platform, cx: &mut TestAppContext) -> WindowTester<'_> {
    let setup = SampleSetup {
        platform,
        ..SampleSetup::default()
    };
    let window = WindowTester::open(setup, cx);
    window.cx.update(|_, cx| cx.set_reduce_motion(true));
    window
}

fn low_window(cx: &mut TestAppContext) -> WindowTester<'_> {
    let window = window_on(Platform::Mac, cx);
    window.cx.simulate_resize(size(px(WIDTH), px(LOW_HEIGHT)));
    window
}

fn scroll_over(selector: &str, delta: ScrollDelta, window: &mut WindowTester<'_>) {
    let position = window.place_of(selector).center();
    window.cx.simulate_event(ScrollEvent {
        position,
        delta,
        ..ScrollEvent::default()
    });
    window.cx.run_until_parked();
}

impl ScrolledList<'_> {
    fn distance_moved_by(&self, delta: ScrollDelta, window: &mut WindowTester<'_>) -> Pixels {
        let top_before = window.place_of(self.row).top();
        scroll_over(self.pointed_at, delta, window);
        top_before - window.place_of(self.row).top()
    }

    fn assert_a_slow_notch_moves_three_lines(&self, window: &mut WindowTester<'_>) {
        let row = self.row;
        let distance = self.distance_moved_by(notches_down(SLOW_NOTCH_ON_A_MAC), window);

        let difference = (distance - lines(LINES_FOR_A_NOTCH)).abs();
        assert!(
            difference < px(SMALLEST_DIFFERENCE),
            "{row} moved {distance}"
        );
    }
}

fn notches_down(lines: f32) -> ScrollDelta {
    ScrollDelta::Lines(point(0.0, -lines))
}

fn lines(count: f32) -> Pixels {
    px(LINE_OF_THE_WINDOW * count)
}

#[gpui::test]
fn a_slow_notch_moves_the_settings_three_lines(cx: &mut TestAppContext) {
    let mut window = low_window(cx);
    window.change(|application, cx| application.open_settings(SettingsPage::General, cx));

    SETTINGS.assert_a_slow_notch_moves_three_lines(&mut window);
}

#[gpui::test]
fn a_slow_notch_moves_the_tab_list_three_lines(cx: &mut TestAppContext) {
    let mut window = low_window(cx);
    let first_tab = window.shown_tab().id;
    for _ in 0..MORE_THAN_FIT {
        window.change(Application::open_default_tab);
    }
    window.change(|application, cx| application.show_tab(first_tab, cx));

    let first_row = format!("tab-{first_tab}");
    list_around(&first_row).assert_a_slow_notch_moves_three_lines(&mut window);
}

#[gpui::test]
fn a_slow_notch_moves_the_bell_list_three_lines(cx: &mut TestAppContext) {
    let mut window = low_window(cx);
    let mut newest_row = String::new();
    for _ in 0..MORE_THAN_FIT {
        let hidden_pane = window.focused_pane();
        newest_row = format!("notice-{hidden_pane}");
        window.change(Application::open_default_tab);
        window.receive(notice_event(hidden_pane, NoticeKind::NeedsYou));
    }
    window.change(Application::switch_notice_list);

    list_around(&newest_row).assert_a_slow_notch_moves_three_lines(&mut window);
}

#[gpui::test]
fn a_slow_notch_moves_a_long_menu_three_lines(cx: &mut TestAppContext) {
    let mut window = low_window(cx);
    let tab = window.shown_tab().id;
    window.click(&format!("tab-more-{tab}"));

    list_around("menu item: Rename").assert_a_slow_notch_moves_three_lines(&mut window);
}

#[gpui::test]
fn a_slow_notch_moves_a_long_dropdown_three_lines(cx: &mut TestAppContext) {
    let mut window = window_on(Platform::Mac, cx);
    window.change(|application, cx| application.open_settings(SettingsPage::Look, cx));
    window.go_to_with_tab_key("Zoom");
    window.click("Zoom");

    list_around("choice: 110%").assert_a_slow_notch_moves_three_lines(&mut window);
}

#[gpui::test]
fn a_slow_notch_moves_the_list_of_a_question_three_lines(cx: &mut TestAppContext) {
    let mut window = window_on(Platform::Mac, cx);
    for number in 0..MORE_THAN_FIT {
        let pane = window.focused_pane();
        window.receive(running_event(pane, &format!("command {number}")));
        window.change(Application::open_default_tab);
    }
    window.change(Application::quit_when_agreed);

    list_around("stopped: command 0").assert_a_slow_notch_moves_three_lines(&mut window);
}

#[gpui::test]
fn a_notch_over_a_terminal_moves_its_text_once(cx: &mut TestAppContext) {
    let mut window = low_window(cx);
    let pane = window.focused_pane();
    let notch = match Platform::current() {
        Platform::Mac => SLOW_NOTCH_ON_A_MAC,
        Platform::Windows => USUAL_NOTCH_ON_WINDOWS,
    };

    scroll_over(
        &format!("pane-{pane}"),
        ScrollDelta::Lines(point(0.0, notch)),
        &mut window,
    );

    let scrolled = Request::Pane {
        pane,
        request: PaneRequest::Scroll(ScrollMove::LinesUp(3)),
    };
    let requests = window.requests.all();
    assert_eq!(
        requests
            .into_iter()
            .filter(|request| *request == scrolled)
            .count(),
        1
    );
}

#[gpui::test]
fn a_trackpad_moves_a_list_exactly_as_far_as_the_fingers(cx: &mut TestAppContext) {
    let mut window = low_window(cx);
    window.change(|application, cx| application.open_settings(SettingsPage::General, cx));

    let swipe = ScrollDelta::Pixels(point(px(0.0), px(-7.0)));
    let distance = SETTINGS.distance_moved_by(swipe, &mut window);

    assert_eq!(distance, px(7.0));
}

#[test]
fn a_notch_on_windows_and_a_trackpad_are_left_to_the_lists() {
    let notch = scroll_with(notches_down(USUAL_NOTCH_ON_WINDOWS));
    let swipe = scroll_with(ScrollDelta::Pixels(point(px(0.0), px(1.0))));

    assert_eq!(distance_on(Platform::Windows, &notch), None);
    assert_eq!(distance_on(Platform::Windows, &swipe), None);
    assert_eq!(distance_on(Platform::Mac, &swipe), None);
}

#[test]
fn a_notch_turned_sideways_by_shift_stays_sideways() {
    let notch = scroll_with(ScrollDelta::Lines(point(SLOW_NOTCH_ON_A_MAC, 0.0)));

    let distance = distance_on(Platform::Mac, &notch);

    assert_eq!(distance, Some(point(lines(LINES_FOR_A_NOTCH), px(0.0))));
}

fn scroll_with(delta: ScrollDelta) -> ScrollEvent {
    ScrollEvent {
        delta,
        ..ScrollEvent::default()
    }
}

fn distance_on(platform: Platform, event: &ScrollEvent) -> Option<Point<Pixels>> {
    distance_of_mac_notches(event, platform, lines(1.0))
}
