use gpui::{
    App, DispatchPhase, IntoElement, Pixels, PlatformInput, Point, ScrollDelta, ScrollEvent,
    Styled as _, Window, canvas,
};
use omegaterm_engine::contract::shells::Platform;

use crate::terminal_pane::wheel::lines_for_mac_notches;

pub fn whole_notches_for_lists(platform: Platform) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |_, (), window, _| listen_to_notches(platform, window),
    )
    .absolute()
    .size_0()
}

fn listen_to_notches(platform: Platform, window: &mut Window) {
    let line_height = window.line_height();
    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
        if phase != DispatchPhase::Capture {
            return;
        }
        if let Some(distance) = distance_of_mac_notches(event, platform, line_height) {
            cx.stop_propagation();
            let moving_exactly = ScrollEvent {
                delta: ScrollDelta::Pixels(distance),
                ..event.clone()
            };
            send_again(moving_exactly, window, cx);
        }
    });
}

fn send_again(event: ScrollEvent, window: &Window, cx: &mut App) {
    window.defer(cx, move |window, cx| {
        window.dispatch_event(PlatformInput::Scroll(event), cx);
    });
}

pub fn distance_of_mac_notches(
    event: &ScrollEvent,
    platform: Platform,
    line_height: Pixels,
) -> Option<Point<Pixels>> {
    match (platform, event.delta) {
        (Platform::Mac, ScrollDelta::Lines(turned)) => {
            Some(turned.map(|lines| line_height * lines_for_mac_notches(lines)))
        }
        _ => None,
    }
}
