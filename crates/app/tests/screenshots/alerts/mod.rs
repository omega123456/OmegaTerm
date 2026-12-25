use gpui::App;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::activity::ExitStatus;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::notices::NoticeKind;
use omegaterm_engine::contract::requests::VisiblePanes;
use omegaterm_engine::contract::settings::Settings;

use crate::sample_events::{command_notice_event, notice_event};
use crate::sample_window::sample_window;
use crate::support::{Screen, assert_matches_accepted};

fn hidden_panes(application: &Application) -> Vec<PaneId> {
    let workspace = application.workspace();
    let visible = workspace.visible_panes();
    workspace
        .all_panes()
        .into_iter()
        .filter(|pane| !visible.contains(pane))
        .collect()
}

pub fn receive_notices(application: &gpui::Entity<Application>, cx: &mut App) {
    application.update(cx, |application, cx| {
        application.report_visible_panes(VisiblePanes {
            panes: application.workspace().visible_panes(),
            is_app_in_front: true,
        });
        let events: [fn(PaneId) -> Event; 3] = [
            |pane| notice_event(pane, NoticeKind::MayBeWaiting),
            |pane| command_notice_event(pane, Some(ExitStatus(101))),
            |pane| notice_event(pane, NoticeKind::NeedsYou),
        ];
        for (pane, event) in hidden_panes(application).into_iter().zip(events) {
            application.receive(event(pane), cx);
        }
    });
}

#[test]
fn two_popups_look_as_accepted() {
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(Settings::default(), cx));

    let screenshot = screen.show_main_window(&application, |cx| receive_notices(&application, cx));

    assert_matches_accepted("popups", &screenshot);
}

#[test]
fn the_bell_list_looks_as_accepted() {
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(Settings::default(), cx));

    let screenshot = screen.show_main_window(&application, |cx| {
        receive_notices(&application, cx);
        application.update(cx, Application::switch_notice_list);
    });

    assert_matches_accepted("bell_list", &screenshot);
}
