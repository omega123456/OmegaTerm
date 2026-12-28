use gpui::TestAppContext;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::remote::{LoginNotice, RepeatableLogin, ServerName, ServerSplit};
use omegaterm_engine::contract::shells::CommandLineKind;

use super::sample_application::SampleSetup;
use super::sample_events::{branch_event, project_event, server_event, shown_folder_event};
use super::window_tester::WindowTester;

pub const FOLDER_ON_SERVER: &str = "/srv/secret-api";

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

pub fn login_to(server: &str) -> RepeatableLogin {
    RepeatableLogin {
        server: ServerName::new(server),
        command: format!("ssh -J jump {server}"),
        folder: Some(FOLDER_ON_SERVER.into()),
    }
}

pub const fn split_event(pane: PaneId, split: Option<ServerSplit>) -> Event {
    Event::Pane {
        pane,
        event: PaneEvent::ServerSplitChanged(split),
    }
}

pub fn log_in(window: &mut WindowTester<'_>, server: &str) {
    let pane = window.focused_pane();
    for event in events_in_a_project_on(server, pane) {
        window.receive(event);
    }
    let login = login_to(server);
    window.receive(split_event(pane, Some(ServerSplit::Repeats(login))));
}

pub fn window_on<'test>(server: &str, cx: &'test mut TestAppContext) -> WindowTester<'test> {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    log_in(&mut window, server);
    window
}

pub const fn login_notice_event(pane: PaneId, notice: Option<LoginNotice>) -> Event {
    Event::Pane {
        pane,
        event: PaneEvent::LoginNoticeChanged(notice),
    }
}
