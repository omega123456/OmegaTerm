use gpui::TestAppContext;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::problems::Problem;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

use super::sample_offers::{agents_of, has_text, message, receive_agents, receive_one_agent};

#[gpui::test]
fn the_new_pane_starts_with_the_agent(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let agent = receive_one_agent(&mut window);

    window.click("place-below_starter");

    let opened = window.focused_pane();
    let starts_the_agent = |request: &Request| match request {
        Request::OpenPane { launch, .. } => {
            launch.pane == opened
                && launch.is_agent_wanted_now
                && launch.resumed_agent == Some(agent.attached.clone())
        }
        _ => false,
    };
    assert!(window.has_sent(starts_the_agent));
    assert!(!window.is_on_screen("agent-card"));
    assert_eq!(
        message(&window).unwrap(),
        "Opened \"Fix the login\" below the agent that started it"
    );
}

#[gpui::test]
fn undo_closes_the_panes_and_asks_again(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.split_to_the_right();
    let before = window.shown_tab().splits;
    let agents = agents_of(window.focused_pane(), 2);
    receive_agents(&mut window, &agents);
    window.click("place-right");
    assert_eq!(window.shown_tab().splits.pane_ids().len(), 4);

    window.click("after-opening-agents");

    assert_eq!(window.shown_tab().splits, before);
    assert!(window.is_on_screen("agent-card"));
}

#[gpui::test]
fn several_agents_share_one_new_tab(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let agents = agents_of(window.focused_pane(), 3);
    receive_agents(&mut window, &agents);

    window.click("place-new_tab");

    assert_eq!(window.workspace().layout().tabs.len(), 2);
    assert_eq!(window.shown_tab().splits.pane_ids().len(), 3);
    assert_eq!(
        message(&window).unwrap(),
        "Opened 3 agents together in a new tab"
    );
}

#[gpui::test]
fn the_view_stays_when_the_starter_is_in_another_tab(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let agents = agents_of(window.focused_pane(), 1);
    window.change(|application, cx| application.open_default_tab(cx));
    let shown = window.focused_pane();
    receive_agents(&mut window, &agents);

    window.click("place-below_starter");
    assert_eq!(window.focused_pane(), shown);
    assert!(window.has_keyboard_on("Terminal"));

    window.click("after-opening-agents");
    let agent = window.shown_tab().focused_pane;
    assert!(window.workspace().shows_background_agent(agent));
}

#[gpui::test]
fn an_agent_that_could_not_be_opened_is_offered_again(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let starter = window.focused_pane();
    receive_one_agent(&mut window);
    window.click("place-below_starter");
    let opened = window.focused_pane();

    window.receive(Event::ProblemFound(Problem::AgentNotOpened {
        pane: opened,
    }));

    assert_eq!(window.workspace().all_panes(), [starter]);
    assert!(has_text(&mut window, "Could not open \"Fix the login\""));
    window.click("try-to-open-again");
    assert!(window.is_on_screen("place-below_starter"));
}

#[gpui::test]
fn an_agent_that_ended_before_it_opened_is_only_mentioned(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    receive_one_agent(&mut window);
    window.click("place-below_starter");
    let opened = window.focused_pane();
    receive_agents(&mut window, &[]);

    window.receive(Event::ProblemFound(Problem::AgentNotOpened {
        pane: opened,
    }));

    assert!(!window.is_on_screen("agent-card"));
    assert_eq!(
        message(&window).unwrap(),
        "The agent has ended, so it can't be opened"
    );
}

#[gpui::test]
fn a_closed_viewer_leaves_its_agent_under_the_bell(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    receive_one_agent(&mut window);
    window.click("place-below_starter");

    window.press_shortcut(ShortcutAction::ClosePane);

    assert!(!window.is_on_screen("agent-card"));
    let waiting = window.application.read_with(window.cx, |application, _| {
        application.agent_offers().waiting_count()
    });
    assert_eq!(waiting, 1);
}
