use gpui::{App, Bounds, Entity, Pixels, point, px, size};
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::activity::ExitStatus;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::notices::NoticeKind;
use omegaterm_engine::contract::requests::VisiblePanes;

use crate::sample_events::{command_notice_event, notice_event};
use crate::scene::Scene;

const POPUPS: Bounds<Pixels> = Bounds {
    origin: point(px(790.0), px(505.0)),
    size: size(px(310.0), px(155.0)),
};
const BELL_LIST: Bounds<Pixels> = Bounds {
    origin: point(px(0.0), px(40.0)),
    size: size(px(340.0), px(270.0)),
};

fn hidden_panes(application: &Application) -> Vec<PaneId> {
    let workspace = application.workspace();
    let visible = workspace.visible_panes();
    workspace
        .all_panes()
        .into_iter()
        .filter(|pane| !visible.contains(pane))
        .collect()
}

fn receive_notices(application: &Entity<Application>, cx: &mut App) {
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
    Scene::of("popups", POPUPS).assert_matches_in_both_themes(receive_notices);
}

#[test]
fn the_bell_list_looks_as_accepted() {
    Scene::of("bell_list", BELL_LIST).assert_matches_in_both_themes(|application, cx| {
        receive_notices(application, cx);
        application.update(cx, Application::switch_notice_list);
    });
}
