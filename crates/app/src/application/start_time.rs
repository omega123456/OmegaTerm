use std::time::Instant;

use gpui::{App, Entity};
use omegaterm_engine::contract::events::PaneEvent;

use super::events::{ApplicationEvent, ReceivedPaneEvent};
use super::state::Application;

pub fn log_when_first_command_line_shows(
    started: Instant,
    application: &Entity<Application>,
    cx: &mut App,
) {
    let mut not_logged_yet = Some(started);
    cx.subscribe(application, move |_, event, _| {
        if !shows_command_line(event) {
            return;
        }
        if let Some(started) = not_logged_yet.take() {
            let milliseconds = started.elapsed().as_millis();
            log::info!("The first command line was ready after {milliseconds} ms");
        }
    })
    .detach();
}

fn shows_command_line(event: &ApplicationEvent) -> bool {
    match event {
        ApplicationEvent::PaneChanged(ReceivedPaneEvent {
            event: PaneEvent::ScreenChanged(snapshot),
            ..
        }) => snapshot.command_line.is_some(),
        _ => false,
    }
}
