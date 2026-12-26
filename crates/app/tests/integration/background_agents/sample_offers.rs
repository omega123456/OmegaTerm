use std::time::Duration;

use omegaterm_engine::contract::background_agents::{BackgroundAgent, BackgroundStarter};
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;

use crate::support::sample_events::background_agent;
use crate::support::window_tester::WindowTester;

pub const TIME_FOR_ONE_GROUP: Duration = Duration::from_secs(2);

pub const fn from(pane: PaneId) -> BackgroundStarter {
    BackgroundStarter::Pane(pane)
}

pub fn agents_of(pane: PaneId, count: usize) -> Vec<BackgroundAgent> {
    (1..=count)
        .map(|number| background_agent(&format!("Agent {number} of {pane}"), from(pane)))
        .collect()
}

pub fn receive_agents(window: &mut WindowTester<'_>, agents: &[BackgroundAgent]) {
    window.receive(Event::BackgroundAgentsChanged(agents.to_vec()));
}

pub fn receive_one_agent(window: &mut WindowTester<'_>) -> BackgroundAgent {
    let agent = background_agent("Fix the login", from(window.focused_pane()));
    receive_agents(window, std::slice::from_ref(&agent));
    agent
}

pub fn agents_from_many_projects(window: &mut WindowTester<'_>, projects: usize) {
    for _ in 1..projects {
        window.change(|application, cx| application.open_default_tab(cx));
    }
    let panes = window.workspace().all_panes();
    let agents: Vec<BackgroundAgent> = panes
        .into_iter()
        .flat_map(|pane| agents_of(pane, 1))
        .collect();
    receive_agents(window, &agents);
}

pub fn has_text(window: &mut WindowTester<'_>, text: &str) -> bool {
    window
        .accessible_elements()
        .iter()
        .any(|element| element.label() == text)
}

pub fn message(window: &WindowTester<'_>) -> Option<String> {
    window.application.read_with(window.cx, |application, _| {
        application.feedback().map(|feedback| feedback.text())
    })
}
