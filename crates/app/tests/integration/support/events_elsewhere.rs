use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::shells::CommandLineKind;

use super::sample_events::{branch_event, project_event, server_event, shown_folder_event};

pub const fn command_line_event(pane: PaneId, command_line: CommandLineKind) -> Event {
    Event::Pane {
        pane,
        event: PaneEvent::CommandLineChanged(command_line),
    }
}

pub fn events_in_a_project_on(server: &str, pane: PaneId) -> [Event; 4] {
    [
        server_event(pane, Some(server)),
        shown_folder_event(pane, Some("~/api")),
        project_event(pane, "api"),
        branch_event(pane, "main"),
    ]
}
