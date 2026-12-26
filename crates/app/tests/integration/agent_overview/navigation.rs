use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{TestAppContext, px, size};
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::agents::{AgentReport, AgentStatus};
use omegaterm_engine::contract::background_agents::BackgroundStarter;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::requests::{PaneRequest, Request};
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::contract::worktrees::RepositoryPlace;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{
    agent_event, background_agent, branch_event, claude, codex, event_of_agent, home,
};
use crate::support::window_tester::WindowTester;
use crate::support::worktrees::{main_checkout, repository_event, worktree_event};

use super::{BUTTON, FILTER, LIST, has_text, row_selector, selected};

struct HiddenAgents {
    waiting: PaneId,
    working: PaneId,
    failed: PaneId,
}

fn hidden_agents(window: &mut WindowTester<'_>) -> HiddenAgents {
    let waiting = window.focused_pane();
    window.receive(repository_event(waiting, main_checkout()));
    window.split_to_the_right();
    let working = window.focused_pane();
    window.receive(worktree_event(working, "ui/tabs"));
    window.receive(branch_event(working, "ui/tabs"));
    window.press_shortcut(ShortcutAction::Zoom);
    window.change(Application::open_default_tab);
    let failed = window.focused_pane();
    let other_folder = home().join("another").join("omegaTerm");
    let unrelated = RepositoryPlace {
        main_folder: other_folder.clone(),
        folder: other_folder,
        ..main_checkout()
    };
    window.receive(repository_event(failed, unrelated));
    window.receive(branch_event(failed, "deploy"));
    window.receive(agent_event(waiting, AgentStatus::NeedsYou));
    window.receive(event_of_agent(codex(), working, AgentStatus::Working));
    window.receive(agent_event(failed, AgentStatus::Failed));
    window.change(Application::open_default_tab);
    HiddenAgents {
        waiting,
        working,
        failed,
    }
}

#[gpui::test]
fn a_waiting_agent_in_a_hidden_split_comes_first_and_enter_reveals_it(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let agents = hidden_agents(&mut window);
    let original = window.focused_pane();
    let offers = vec![background_agent(
        "unopened",
        BackgroundStarter::Pane(agents.waiting),
    )];
    window.receive(Event::BackgroundAgentsChanged(offers));

    let sent_before = window.requests.all().len();
    window.click(BUTTON);
    assert!(window.has_keyboard_on(FILTER));
    assert!(has_text(&mut window, "3 open"));
    let new_requests = window.requests.all();
    assert_eq!(
        new_requests[sent_before..],
        [Request::Pane {
            pane: original,
            request: PaneRequest::ChangeFocus { is_focused: false },
        }]
    );
    assert_eq!(window.focused_pane(), original);
    assert!(selected(
        &mut window,
        "Claude Code, omegaTerm · ~/code/omegaTerm, Needs you"
    ));
    assert!(
        window.place_of(&row_selector(agents.waiting)).top()
            < window.place_of(&row_selector(agents.working)).top()
    );

    window.press("enter");
    assert_eq!(window.focused_pane(), agents.waiting);
    assert!(!window.is_on_screen(LIST));
    assert!(window.has_keyboard_on("Terminal"));
    assert_eq!(window.shown_tab().zoomed_pane, None);
}

#[gpui::test]
fn filtering_distinguishes_repositories_with_the_same_name(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let agents = hidden_agents(&mut window);
    window.press_shortcut(ShortcutAction::AgentOverview);

    window.type_instead("ANOTHER");
    assert!(has_text(&mut window, "1 of 3"));
    assert!(!window.is_on_screen(&row_selector(agents.waiting)));
    assert!(!window.is_on_screen(&row_selector(agents.working)));
    assert!(selected(
        &mut window,
        "Claude Code, omegaTerm · ~/another/omegaTerm, Failed, deploy"
    ));

    window.type_instead("CLAUDE");
    assert!(has_text(&mut window, "2 of 3"));
    assert!(window.is_on_screen(&row_selector(agents.waiting)));
    window.click(&row_selector(agents.failed));
    assert_eq!(window.focused_pane(), agents.failed);
    assert!(!window.is_on_screen(LIST));
}

#[gpui::test]
fn end_scrolls_the_selected_row_into_view_in_a_small_window(cx: &mut TestAppContext) {
    const STATUS_AGE: Duration = Duration::from_secs(4_200);
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let agents = hidden_agents(&mut window);
    window.receive(Event::Pane {
        pane: agents.failed,
        event: PaneEvent::AgentChanged(Some(AgentReport {
            agent: Arc::new(claude()),
            status: AgentStatus::Failed,
            status_since: Instant::now() - STATUS_AGE,
            current_action: None,
            percentage: None,
        })),
    });
    let smallest = size(px(420.0), px(280.0));
    window.cx.simulate_resize(smallest);
    window.press_shortcut(ShortcutAction::AgentOverview);
    window.press("end");

    let list = window.place_of(LIST);
    let row = window.place_of(&row_selector(agents.failed));
    assert_eq!(list.center().x, smallest.width / 2.0);
    assert!(row.top() >= list.top() && row.bottom() <= list.bottom());
    let failed = window
        .accessible(
            "Button",
            "Claude Code, omegaTerm · ~/another/omegaTerm, Failed, deploy",
        )
        .unwrap();
    assert_eq!(*failed.state("description"), "Time in status: 1h 10m");
    window.press("enter");
    assert_eq!(window.focused_pane(), agents.failed);
}

#[gpui::test]
fn selection_survives_status_changes_and_moves_to_a_neighbor_when_a_pane_closes(
    cx: &mut TestAppContext,
) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let agents = hidden_agents(&mut window);
    let newcomer = window.focused_pane();
    window.click(BUTTON);
    window.press("end up");
    assert!(selected(
        &mut window,
        "Codex, omegaTerm · ~/code/omegaTerm, Working, ui/tabs"
    ));

    window.receive(event_of_agent(
        codex(),
        agents.working,
        AgentStatus::MayBeWaiting,
    ));
    window.receive(agent_event(agents.waiting, AgentStatus::Done));
    window.receive(worktree_event(newcomer, "last"));
    window.receive(branch_event(newcomer, "last"));
    window.receive(event_of_agent(codex(), newcomer, AgentStatus::NeedsYou));
    assert!(
        window.place_of(&row_selector(agents.working)).top()
            < window.place_of(&row_selector(newcomer)).top()
    );
    assert!(selected(
        &mut window,
        "Codex, omegaTerm · ~/code/omegaTerm, May be waiting, ui/tabs"
    ));
    assert!(window.has_keyboard_on(FILTER));

    window.receive(Event::Pane {
        pane: agents.working,
        event: PaneEvent::Closed,
    });
    assert!(selected(
        &mut window,
        "Codex, omegaTerm · ~/code/omegaTerm, Needs you, last"
    ));
    window.press("home down end");
    assert!(selected(
        &mut window,
        "Claude Code, omegaTerm · ~/another/omegaTerm, Failed, deploy"
    ));
    window.press("escape");
    assert_eq!(window.focused_pane(), newcomer);
    assert!(window.has_keyboard_on("Terminal"));
}
