use std::time::Duration;

use gpui::{TestAppContext, px, size};
use omegaterm_engine::contract::agents::{AgentDescription, AgentId, AgentStatus};
use omegaterm_engine::contract::background_agents::BackgroundStarter;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::requests::{PaneRequest, Request};
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{
    agent_event, background_agent, branch_event, claude, codex, event_of_agent,
};
use crate::support::window_tester::WindowTester;
use crate::support::worktrees::{main_checkout, repository_event, worktree_event};

use super::agent_samples::{AgentSample, agent_with, hidden_agents};
use super::support::{
    PALETTE, ROWS, SEARCH, click_row, has_text, names, open_named_tab, open_palette, position_of,
    rename_shown_tab, rows, selected_row,
};

const FLICKER: &str = "Fix resize flicker";
const NIGHTLY: &str = "Nightly build";
const DRAGGING: &str = "Keep filter while dragging";
const ROW_OF_FLICKER: &str =
    "Fix resize flicker, Needs you, Claude Code, omegaTerm · ~/code/omegaTerm";
const ROW_OF_NIGHTLY: &str =
    "Nightly build, Failed, Claude Code, omegaTerm · ~/another/omegaTerm, deploy";
const ROW_OF_DRAGGING: &str =
    "Keep filter while dragging, Working, Codex, omegaTerm · ~/code/omegaTerm, ui/tabs";

fn open_agents(window: &mut WindowTester<'_>) {
    window.press_shortcut(ShortcutAction::AgentOverview);
    assert!(window.is_on_screen(PALETTE));
}

fn shown_headings(window: &mut WindowTester<'_>) -> Vec<&'static str> {
    let labels = AgentStatus::ALL.iter().map(|status| status.label());
    let mut shown: Vec<&str> = labels
        .filter(|label| window.is_on_screen(&heading_called(label)))
        .collect();
    shown.sort_by_key(|label| window.place_of(&heading_called(label)).top());
    shown
}

fn heading_called(label: &str) -> String {
    format!("palette-heading-{label}")
}

fn time_in_status(row: &str, window: &mut WindowTester<'_>) -> String {
    let row = window.accessible("Button", row).unwrap();
    row.state("description").as_str().unwrap().to_owned()
}

fn has_time_that_passes(window: &WindowTester<'_>) -> bool {
    window.application.read_with(&*window.cx, |application, _| {
        application.shows_passing_time()
    })
}

fn named_task(pane: PaneId, task: &str, status: AgentStatus) -> Event {
    agent_with(
        pane,
        AgentSample {
            agent: claude(),
            status,
            task: Some(task),
            age: Duration::from_secs(30),
        },
    )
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
    open_agents(&mut window);
    assert!(window.has_keyboard_on(SEARCH));
    assert!(has_text("Agents, 3", &mut window));
    assert!(window.accessible("Button", "Go to pane").is_some());
    let mut new_requests = window.requests.all().split_off(sent_before);
    new_requests.retain(|request| !matches!(request, Request::ProjectCommands(_)));
    assert_eq!(
        new_requests,
        [Request::Pane {
            pane: original,
            request: PaneRequest::ChangeFocus { is_focused: false },
        }]
    );
    assert_eq!(window.focused_pane(), original);
    assert_eq!(selected_row(&mut window).unwrap(), ROW_OF_FLICKER);
    assert_eq!(
        rows(&mut window),
        [ROW_OF_FLICKER, ROW_OF_NIGHTLY, ROW_OF_DRAGGING]
    );
    assert_eq!(
        shown_headings(&mut window),
        ["Needs you", "Failed", "Working"]
    );

    window.press("enter");
    assert_eq!(window.focused_pane(), agents.waiting);
    assert!(!window.is_on_screen(PALETTE));
    assert!(window.has_keyboard_on("Terminal"));
    assert_eq!(window.shown_tab().zoomed_pane, None);
}

#[gpui::test]
fn agents_that_may_be_waiting_join_those_that_need_you_and_idle_ones_come_last(
    cx: &mut TestAppContext,
) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    for (task, status) in [
        ("Rest", AgentStatus::Idle),
        ("Halt", AgentStatus::Stopped),
        ("Guess", AgentStatus::MayBeWaiting),
        ("Build", AgentStatus::Working),
        ("Ship", AgentStatus::Done),
        ("Break", AgentStatus::Failed),
        ("Ask", AgentStatus::NeedsYou),
    ] {
        let pane = open_named_tab("Agent", &mut window);
        window.receive(named_task(pane, task, status));
    }

    open_agents(&mut window);

    assert_eq!(
        names(&mut window),
        ["Ask", "Guess", "Break", "Ship", "Build", "Halt", "Rest"]
    );
    assert_eq!(
        shown_headings(&mut window),
        ["Needs you", "Failed", "Done", "Working", "Stopped", "Idle"]
    );
    assert!(rows(&mut window)[1].starts_with("Guess, May be waiting, "));
}

#[gpui::test]
fn only_the_filter_agents_shows_the_pane_below_the_palette(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let current = window.focused_pane();
    window.receive(named_task(current, FLICKER, AgentStatus::Working));
    open_palette(&mut window);
    assert!(has_text("Agents, 1", &mut window));
    assert!(has_text("Panes, 0", &mut window));
    assert!(!names(&mut window).contains(&FLICKER.into()));

    window.click("palette-filter-panes");
    assert!(names(&mut window).is_empty());
    window.click("palette-filter-agents");
    assert_eq!(names(&mut window), [FLICKER]);

    window.press("enter");
    assert!(!window.is_on_screen(PALETTE));
    assert_eq!(window.focused_pane(), current);
    assert!(window.has_keyboard_on("Terminal"));
}

#[gpui::test]
fn a_search_finds_agents_by_everything_that_describes_them(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let agents = hidden_agents(&mut window);
    window.receive(agent_with(
        agents.working,
        AgentSample {
            agent: AgentDescription {
                id: AgentId("openai".into()),
                ..codex()
            },
            status: AgentStatus::Working,
            task: Some(DRAGGING),
            age: Duration::from_secs(48),
        },
    ));
    open_agents(&mut window);

    for (typed, found) in [
        ("flicker", vec![FLICKER]),
        ("window bugs", vec![FLICKER, DRAGGING]),
        ("ANOTHER", vec![NIGHTLY]),
        ("ui/tabs", vec![DRAGGING]),
        ("CLAUDE", vec![FLICKER, NIGHTLY]),
        ("codex", vec![DRAGGING]),
        ("openai", vec![DRAGGING]),
        ("needs you", vec![FLICKER]),
    ] {
        window.type_instead(typed);
        assert_eq!(names(&mut window), found, "{typed}");
        let count = format!("Agents, {}", found.len());
        assert!(has_text(&count, &mut window), "{typed}");
    }

    window.type_instead("claude");
    click_row(NIGHTLY, &mut window);
    assert_eq!(window.focused_pane(), agents.failed);
    assert!(!window.is_on_screen(PALETTE));
}

#[gpui::test]
fn task_falls_back_to_tab_name_when_title_repeats_agent_or_project(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let repeated_agent = window.focused_pane();
    rename_shown_tab("Resize bug", &mut window);
    window.receive(repository_event(repeated_agent, main_checkout()));
    window.receive(named_task(
        repeated_agent,
        "Claude Code",
        AgentStatus::NeedsYou,
    ));
    let repeated_project = open_named_tab("Release notes", &mut window);
    window.receive(repository_event(repeated_project, main_checkout()));
    window.receive(named_task(
        repeated_project,
        "omegaTerm",
        AgentStatus::Working,
    ));

    open_agents(&mut window);

    assert_eq!(
        rows(&mut window),
        [
            "Resize bug, Needs you, Claude Code, omegaTerm",
            "Release notes, Working, Claude Code, omegaTerm",
        ]
    );
}

#[gpui::test]
fn end_scrolls_the_selected_row_into_view_in_a_small_window(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let agents = hidden_agents(&mut window);
    let smallest = size(px(420.0), px(280.0));
    window.cx.simulate_resize(smallest);
    open_agents(&mut window);
    window.press("end");

    assert_eq!(selected_row(&mut window).unwrap(), ROW_OF_DRAGGING);
    let palette = window.place_of(PALETTE);
    let shown_rows = window.place_of(ROWS);
    let position = position_of(DRAGGING, &mut window);
    let row = window.place_of(&format!("palette-row-{position}"));
    assert_eq!(palette.center().x, smallest.width / 2.0);
    assert!(row.top() >= shown_rows.top() && row.bottom() <= shown_rows.bottom());
    window.press("enter");
    assert_eq!(window.focused_pane(), agents.working);
}

#[gpui::test]
fn rows_stay_in_place_on_status_change_and_reorder_on_reopen(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let agents = hidden_agents(&mut window);
    let newcomer = window.focused_pane();
    open_agents(&mut window);
    window.press("end");

    window.receive(agent_with(
        agents.working,
        AgentSample {
            agent: codex(),
            status: AgentStatus::NeedsYou,
            task: Some(DRAGGING),
            age: Duration::from_secs(7_200),
        },
    ));
    window.receive(agent_event(agents.waiting, AgentStatus::Done));
    assert_eq!(names(&mut window), [FLICKER, NIGHTLY, DRAGGING]);
    window.receive(worktree_event(newcomer, "last"));
    window.receive(branch_event(newcomer, "last"));
    window.receive(event_of_agent(codex(), newcomer, AgentStatus::NeedsYou));
    let new_name = "Editing the tab bar";
    assert_eq!(names(&mut window), [FLICKER, new_name, NIGHTLY, DRAGGING]);
    assert!(rows(&mut window)[0].starts_with("Fix resize flicker, Done, "));
    assert_eq!(
        selected_row(&mut window).unwrap(),
        "Keep filter while dragging, Needs you, Codex, omegaTerm · ~/code/omegaTerm, ui/tabs"
    );
    assert!(window.has_keyboard_on(SEARCH));

    window.press("up");
    window.receive(Event::Pane {
        pane: agents.failed,
        event: PaneEvent::Closed,
    });
    assert_eq!(names(&mut window), [FLICKER, new_name, DRAGGING]);
    assert!(selected_row(&mut window).unwrap().starts_with(DRAGGING));

    window.press("escape");
    open_agents(&mut window);
    assert_eq!(names(&mut window), [DRAGGING, new_name, new_name]);
    assert_eq!(shown_headings(&mut window), ["Needs you", "Done"]);
    window.press("escape");
    assert_eq!(window.focused_pane(), newcomer);
    assert!(window.has_keyboard_on("Terminal"));
}

#[gpui::test]
fn the_time_in_status_follows_the_agent_while_the_palette_is_open(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let agents = hidden_agents(&mut window);
    open_agents(&mut window);
    assert_eq!(
        time_in_status(ROW_OF_DRAGGING, &mut window),
        "Time in status: 1h 10m"
    );

    window.receive(agent_with(
        agents.working,
        AgentSample {
            agent: codex(),
            status: AgentStatus::Working,
            task: Some(DRAGGING),
            age: Duration::from_secs(7_500),
        },
    ));

    assert_eq!(
        time_in_status(ROW_OF_DRAGGING, &mut window),
        "Time in status: 2h 5m"
    );
}

#[gpui::test]
fn idle_agents_are_drawn_again_only_while_their_filter_is_shown(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.receive(agent_event(pane, AgentStatus::Idle));
    assert!(!has_time_that_passes(&window));

    open_agents(&mut window);
    assert!(has_time_that_passes(&window));
    window.press("tab");
    assert!(!has_time_that_passes(&window));
}
