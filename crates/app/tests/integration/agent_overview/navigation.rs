use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{TestAppContext, px, size};
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::agents::{AgentDescription, AgentReport, AgentStatus};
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

const FILTER_ALL: &str = "overview-filter-all";
const FILTER_NEEDS_YOU: &str = "overview-filter-needs-you";
const FILTER_WORKING: &str = "overview-filter-working";
const FILTER_FINISHED: &str = "overview-filter-finished";

struct HiddenAgents {
    waiting: PaneId,
    working: PaneId,
    failed: PaneId,
}

struct AgentSample<'text> {
    agent: AgentDescription,
    status: AgentStatus,
    task: Option<&'text str>,
    age: Duration,
}

fn agent_with(pane: PaneId, sample: AgentSample<'_>) -> Event {
    Event::Pane {
        pane,
        event: PaneEvent::AgentChanged(Some(AgentReport {
            agent: Arc::new(sample.agent),
            status: sample.status,
            status_since: Instant::now() - sample.age,
            current_action: sample.task.map(str::to_owned),
            percentage: None,
        })),
    }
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
    let failed_tab = window.shown_tab().id;
    window.change(|application, cx| {
        application.change_with(
            |workspace| workspace.with_renamed_tab(failed_tab, "Nightly build"),
            cx,
        )
    });
    let other_folder = home().join("another").join("omegaTerm");
    let unrelated = RepositoryPlace {
        main_folder: other_folder.clone(),
        folder: other_folder,
        ..main_checkout()
    };
    window.receive(repository_event(failed, unrelated));
    window.receive(branch_event(failed, "deploy"));
    window.receive(agent_with(
        waiting,
        AgentSample {
            agent: claude(),
            status: AgentStatus::NeedsYou,
            task: Some("Fix resize flicker"),
            age: Duration::from_secs(107),
        },
    ));
    window.receive(agent_with(
        working,
        AgentSample {
            agent: codex(),
            status: AgentStatus::Working,
            task: Some("Keep filter while dragging"),
            age: Duration::from_secs(48),
        },
    ));
    window.receive(agent_with(
        failed,
        AgentSample {
            agent: claude(),
            status: AgentStatus::Failed,
            task: None,
            age: Duration::from_secs(120),
        },
    ));
    window.change(Application::open_default_tab);
    HiddenAgents {
        waiting,
        working,
        failed,
    }
}

#[gpui::test]
fn urgent_agents_come_first_and_enter_reveals_the_selected_pane(cx: &mut TestAppContext) {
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
    assert!(has_text(&mut window, "All, 3"));
    assert!(has_text(&mut window, "Needs you, 1"));
    assert!(has_text(&mut window, "Working, 1"));
    assert!(has_text(&mut window, "Finished, 1"));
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
        "Needs you, Fix resize flicker, Claude Code, omegaTerm · ~/code/omegaTerm"
    ));
    assert!(
        window.place_of(&row_selector(agents.waiting)).top()
            < window.place_of(&row_selector(agents.failed)).top()
    );
    assert!(
        window.place_of(&row_selector(agents.failed)).top()
            < window.place_of(&row_selector(agents.working)).top()
    );

    window.press("enter");
    assert_eq!(window.focused_pane(), agents.waiting);
    assert!(!window.is_on_screen(LIST));
    assert!(window.has_keyboard_on("Terminal"));
    assert_eq!(window.shown_tab().zoomed_pane, None);
}

#[gpui::test]
fn search_matches_task_project_branch_agent_and_status_while_keeping_counts(
    cx: &mut TestAppContext,
) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let agents = hidden_agents(&mut window);
    window.press_shortcut(ShortcutAction::AgentOverview);

    window.type_instead("ANOTHER");
    assert!(has_text(&mut window, "All, 3"));
    assert!(!window.is_on_screen(&row_selector(agents.waiting)));
    assert!(!window.is_on_screen(&row_selector(agents.working)));
    assert!(selected(
        &mut window,
        "Failed, Nightly build, Claude Code, omegaTerm · ~/another/omegaTerm, deploy"
    ));

    window.type_instead("failed");
    assert!(window.is_on_screen(&row_selector(agents.failed)));
    assert!(!window.is_on_screen(&row_selector(agents.waiting)));

    window.type_instead("dragging");
    assert!(window.is_on_screen(&row_selector(agents.working)));
    assert!(!window.is_on_screen(&row_selector(agents.failed)));

    window.type_instead("CLAUDE");
    assert!(window.is_on_screen(&row_selector(agents.waiting)));
    assert!(window.is_on_screen(&row_selector(agents.failed)));
    assert!(selected(
        &mut window,
        "Needs you, Fix resize flicker, Claude Code, omegaTerm · ~/code/omegaTerm"
    ));
    window.click(&row_selector(agents.failed));
    assert_eq!(window.focused_pane(), agents.failed);
    assert!(!window.is_on_screen(LIST));
}

#[gpui::test]
fn task_falls_back_to_tab_name_when_title_repeats_agent_or_project(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let repeated_agent = window.focused_pane();
    window.receive(repository_event(repeated_agent, main_checkout()));
    let first_tab = window.shown_tab().id;
    window.change(|application, cx| {
        application.change_with(
            |workspace| workspace.with_renamed_tab(first_tab, "Resize bug"),
            cx,
        )
    });
    window.receive(agent_with(
        repeated_agent,
        AgentSample {
            agent: claude(),
            status: AgentStatus::NeedsYou,
            task: Some("Claude Code"),
            age: Duration::from_secs(30),
        },
    ));

    window.change(Application::open_default_tab);
    let repeated_project = window.focused_pane();
    window.receive(repository_event(repeated_project, main_checkout()));
    let second_tab = window.shown_tab().id;
    window.change(|application, cx| {
        application.change_with(
            |workspace| workspace.with_renamed_tab(second_tab, "Release notes"),
            cx,
        )
    });
    window.receive(agent_with(
        repeated_project,
        AgentSample {
            agent: codex(),
            status: AgentStatus::Working,
            task: Some("omegaTerm"),
            age: Duration::from_secs(30),
        },
    ));

    window.click(BUTTON);
    assert!(selected(
        &mut window,
        "Needs you, Resize bug, Claude Code, omegaTerm"
    ));
    assert!(
        window
            .accessible("Button", "Working, Release notes, Codex, omegaTerm")
            .is_some()
    );
}

#[gpui::test]
fn filters_work_with_tab_and_arrows_and_keep_rows_until_filter_changes(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let agents = hidden_agents(&mut window);
    window.press_shortcut(ShortcutAction::AgentOverview);

    window.press("tab");
    assert!(window.has_keyboard_on("All, 3"));
    window.press("right");
    assert!(window.has_keyboard_on("Needs you, 1"));
    assert!(window.is_on_screen(&row_selector(agents.waiting)));
    assert!(!window.is_on_screen(&row_selector(agents.working)));

    window.receive(agent_with(
        agents.waiting,
        AgentSample {
            agent: claude(),
            status: AgentStatus::Done,
            task: Some("Fix resize flicker"),
            age: Duration::from_secs(5),
        },
    ));
    assert!(has_text(&mut window, "Needs you, 0"));
    assert!(has_text(&mut window, "Finished, 2"));
    assert!(window.is_on_screen(&row_selector(agents.waiting)));

    window.press("right");
    assert!(window.has_keyboard_on("Working, 1"));
    assert!(window.is_on_screen(&row_selector(agents.working)));
    assert!(!window.is_on_screen(&row_selector(agents.waiting)));

    window.press("left");
    assert!(window.has_keyboard_on("Needs you, 0"));
    assert!(has_text(&mut window, "No agents here"));

    window.click(FILTER_FINISHED);
    assert!(window.is_on_screen(&row_selector(agents.waiting)));
    assert!(window.is_on_screen(&row_selector(agents.failed)));
    assert!(!window.is_on_screen(&row_selector(agents.working)));

    window.click(FILTER_ALL);
    assert!(window.is_on_screen(&row_selector(agents.working)));
    assert!(window.is_on_screen(FILTER_NEEDS_YOU));
    assert!(window.is_on_screen(FILTER_WORKING));
}

#[gpui::test]
fn end_scrolls_the_selected_row_into_view_in_a_small_window(cx: &mut TestAppContext) {
    const STATUS_AGE: Duration = Duration::from_secs(4_200);
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let agents = hidden_agents(&mut window);
    window.receive(agent_with(
        agents.working,
        AgentSample {
            agent: codex(),
            status: AgentStatus::Working,
            task: Some("Keep filter while dragging"),
            age: STATUS_AGE,
        },
    ));
    let smallest = size(px(420.0), px(280.0));
    window.cx.simulate_resize(smallest);
    window.press_shortcut(ShortcutAction::AgentOverview);
    window.press("end");

    let list = window.place_of(LIST);
    let row = window.place_of(&row_selector(agents.working));
    assert_eq!(list.center().x, smallest.width / 2.0);
    assert!(row.top() >= list.top() && row.bottom() <= list.bottom());
    let working = window
        .accessible(
            "Button",
            "Working, Keep filter while dragging, Codex, omegaTerm · ~/code/omegaTerm, ui/tabs",
        )
        .unwrap();
    assert_eq!(*working.state("description"), "Time in status: 1h 10m");
    window.press("enter");
    assert_eq!(window.focused_pane(), agents.working);
}

#[gpui::test]
fn rows_stay_in_place_on_status_change_and_reorder_on_reopen(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let agents = hidden_agents(&mut window);
    let newcomer = window.focused_pane();
    window.click(BUTTON);
    window.press("end");
    assert!(selected(
        &mut window,
        "Working, Keep filter while dragging, Codex, omegaTerm · ~/code/omegaTerm, ui/tabs"
    ));

    window.receive(agent_with(
        agents.working,
        AgentSample {
            agent: codex(),
            status: AgentStatus::NeedsYou,
            task: Some("Keep filter while dragging"),
            age: Duration::from_secs(1),
        },
    ));
    window.receive(agent_event(agents.waiting, AgentStatus::Done));
    window.receive(worktree_event(newcomer, "last"));
    window.receive(branch_event(newcomer, "last"));
    window.receive(event_of_agent(codex(), newcomer, AgentStatus::NeedsYou));
    assert!(
        window.place_of(&row_selector(agents.waiting)).top()
            < window.place_of(&row_selector(agents.working)).top()
    );
    assert!(
        window.place_of(&row_selector(agents.working)).top()
            < window.place_of(&row_selector(newcomer)).top()
    );
    assert!(selected(
        &mut window,
        "Needs you, Keep filter while dragging, Codex, omegaTerm · ~/code/omegaTerm, ui/tabs"
    ));
    assert!(window.has_keyboard_on(FILTER));

    window.receive(Event::Pane {
        pane: agents.working,
        event: PaneEvent::Closed,
    });
    assert!(selected(
        &mut window,
        "Needs you, Editing the tab bar, Codex, omegaTerm · ~/code/omegaTerm, last"
    ));

    window.press("escape");
    window.click(BUTTON);
    assert!(
        window.place_of(&row_selector(newcomer)).top()
            < window.place_of(&row_selector(agents.failed)).top()
    );
    assert!(
        window.place_of(&row_selector(agents.failed)).top()
            < window.place_of(&row_selector(agents.waiting)).top()
    );
    window.press("escape");
    assert_eq!(window.focused_pane(), newcomer);
    assert!(window.has_keyboard_on("Terminal"));
}
