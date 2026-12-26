use gpui::{App, Bounds, Entity, Pixels, point, px, size};
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::background_agents::{BackgroundAgent, BackgroundStarter};
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;

use crate::sample_events::background_agent;
use crate::scene::Scene;

const CARD: Bounds<Pixels> = Bounds {
    origin: point(px(740.0), px(190.0)),
    size: size(px(360.0), px(470.0)),
};

fn first_pane_of(application: &Application, tab: &str) -> PaneId {
    let tabs = &application.workspace().layout().tabs;
    let tab = tabs.iter().find(|candidate| candidate.name == tab).unwrap();
    tab.splits.pane_ids()[0]
}

fn agents_of_two_projects(application: &Application) -> Vec<BackgroundAgent> {
    let here = BackgroundStarter::Pane(first_pane_of(application, "Tab bar"));
    let elsewhere = BackgroundStarter::Pane(first_pane_of(application, "Dev server"));
    vec![
        background_agent("Fix the login", here),
        BackgroundAgent {
            status: AgentStatus::NeedsYou,
            ..background_agent("Write tests for the login", here)
        },
        background_agent("New header", elsewhere),
    ]
}

fn receive_agents(application: &Entity<Application>, cx: &mut App) {
    application.update(cx, |application, cx| {
        let agents = agents_of_two_projects(application);
        application.receive(Event::BackgroundAgentsChanged(agents), cx);
    });
}

#[test]
fn the_card_for_new_agents_looks_as_accepted() {
    Scene::of("agent_card", CARD).assert_matches_in_both_themes(receive_agents);
}
