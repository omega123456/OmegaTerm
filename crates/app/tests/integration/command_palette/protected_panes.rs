use gpui::TestAppContext;
use omegaterm_app::application::questions::ClosingTarget;
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::project_commands::{ProjectCommand, ProjectCommandsRequest};
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{agent_event, running_event, waiting_event};
use crate::support::sample_project::{package_command, package_source};
use crate::support::window_tester::WindowTester;

use super::support::{
    PALETTE, ReadProject, click_row, deliver, folder_of, has_text, open_named_tab, open_palette,
    open_project_filter, rename_shown_tab, search_and_choose, types_into_a_pane,
};

fn commands_of(pane: PaneId, window: &WindowTester<'_>) -> Vec<ProjectCommand> {
    let folder = folder_of(pane, window);
    vec![package_command(&folder, "dev", "vite")]
}

fn project_of(pane: PaneId, window: &WindowTester<'_>) -> ReadProject {
    let folder = folder_of(pane, window);
    ReadProject::with(vec![package_source(&folder, commands_of(pane, window))])
}

fn writes_on_a_command_line(request: &Request) -> bool {
    let inserts = matches!(
        request,
        Request::ProjectCommands(ProjectCommandsRequest::Insert(_))
    );
    inserts || types_into_a_pane(request)
}

fn close(pane: PaneId, window: &mut WindowTester<'_>) {
    window.change(|application, cx| {
        application.close_when_agreed(ClosingTarget::Pane(pane), cx);
    });
}

#[gpui::test]
fn going_to_a_waiting_agent_or_a_busy_pane_sends_it_nothing(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let agent = window.focused_pane();
    window.receive(agent_event(agent, AgentStatus::NeedsYou));
    let busy = open_named_tab("Dev server", &mut window);
    window.receive(running_event(busy, "pnpm run dev"));
    open_named_tab("Work", &mut window);

    open_palette(&mut window);
    window.press("enter");
    assert_eq!(window.focused_pane(), agent);

    open_palette(&mut window);
    click_row("Dev server", &mut window);
    assert_eq!(window.focused_pane(), busy);
    assert!(!window.is_on_screen(PALETTE));
    assert!(window.has_keyboard_on("Terminal"));
    assert!(!window.has_sent(writes_on_a_command_line));
}

#[gpui::test]
fn a_command_never_goes_into_a_draft_a_busy_pane_or_an_agent(cx: &mut TestAppContext) {
    let reasons = [
        "Finish or clear the current command line first.",
        "A command is already running in this pane.",
        "Claude Code is using this pane.",
    ];
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    let states: [fn(PaneId) -> Event; 3] = [
        waiting_event,
        |pane| running_event(pane, "cargo test"),
        |pane| agent_event(pane, AgentStatus::NeedsYou),
    ];

    for (state, reason) in states.into_iter().zip(reasons) {
        window.receive(state(pane));
        open_project_filter(&mut window);
        let project = project_of(pane, &window).beside_a_draft();
        deliver(project, &mut window);

        window.press("enter");
        window.click("palette-choose");

        assert!(window.is_on_screen(PALETTE), "{reason}");
        assert!(!window.has_sent(writes_on_a_command_line), "{reason}");
        window.press("escape");
    }
}

#[gpui::test]
fn an_action_does_nothing_when_its_pane_has_closed(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    rename_shown_tab("Other tab", &mut window);
    let source = open_named_tab("Work", &mut window);
    open_palette(&mut window);
    window.type_instead("close pane");
    close(source, &mut window);
    assert!(window.is_on_screen(PALETTE));
    let before = window.workspace();

    window.press("enter");

    assert!(!window.is_on_screen(PALETTE));
    assert_eq!(window.workspace(), before);
    assert_eq!(window.tab_names(), ["Other tab"]);
}

#[gpui::test]
fn a_command_does_nothing_when_its_pane_has_closed(cx: &mut TestAppContext) {
    for keys in ["enter", "cmd-enter", "cmd-d"] {
        let mut window = WindowTester::open(SampleSetup::default(), cx);
        let source = open_named_tab("Work", &mut window);
        window.receive(waiting_event(source));
        open_project_filter(&mut window);
        let project = project_of(source, &window);
        deliver(project, &mut window);
        close(source, &mut window);
        let before = window.workspace();

        window.press(keys);

        assert!(!window.is_on_screen(PALETTE), "{keys}");
        assert_eq!(window.workspace(), before, "{keys}");
        assert!(!window.has_sent(writes_on_a_command_line), "{keys}");
    }
}

#[gpui::test]
fn the_palette_closes_when_the_program_of_its_pane_ends(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let source = open_named_tab("Work", &mut window);
    open_palette(&mut window);

    window.receive(Event::Pane {
        pane: source,
        event: PaneEvent::Closed,
    });

    assert!(!window.is_on_screen(PALETTE));
}

#[gpui::test]
fn a_row_of_a_pane_that_closes_goes_away(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    rename_shown_tab("Notes", &mut window);
    let notes = window.focused_pane();
    let work = open_named_tab("Work", &mut window);
    open_palette(&mut window);
    window.press("tab tab tab");

    close(notes, &mut window);

    assert!(has_text("No other pane is open", &mut window));
    window.press("enter");
    assert_eq!(window.focused_pane(), work);
}

#[gpui::test]
fn a_disabled_action_says_why_and_neither_enter_nor_a_click_runs_it(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let before = window.workspace();
    open_palette(&mut window);

    window.type_instead("new worktree");
    window.press("enter");
    click_row("New worktree", &mut window);
    window.click("palette-choose");

    assert!(window.is_on_screen(PALETTE));
    assert_eq!(window.workspace(), before);
    assert!(!window.has_sent(|request| matches!(request, Request::Worktrees(_))));
    window.press("escape");
    search_and_choose("New terminal tab", &mut window);
    assert_eq!(window.tab_names().len(), 2);
}

#[gpui::test]
fn an_action_leaves_the_pane_that_replaces_the_last_one_alone(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let last_pane = window.focused_pane();
    open_palette(&mut window);
    window.type_instead("split right");
    close(last_pane, &mut window);
    let replacement = window.workspace();
    assert!(replacement.pane(last_pane).is_none());

    window.press("enter");

    assert!(!window.is_on_screen(PALETTE));
    assert_eq!(window.workspace(), replacement);
}

#[gpui::test]
fn without_a_pane_only_what_needs_none_is_available(cx: &mut TestAppContext) {
    let window = WindowTester::open(SampleSetup::default(), cx);
    let reason_for = |action| {
        window.application.read_with(&*window.cx, |application, _| {
            application.availability_of(action, None).reason()
        })
    };

    for action in [
        ShortcutAction::SplitRight,
        ShortcutAction::ClosePane,
        ShortcutAction::Find,
    ] {
        assert_eq!(reason_for(action), Some("Needs an open pane"), "{action}");
    }
    assert_eq!(
        reason_for(ShortcutAction::RenameTab),
        Some("Needs an open tab")
    );
    for action in [
        ShortcutAction::NewTerminal,
        ShortcutAction::NewGroup,
        ShortcutAction::Sidebar,
        ShortcutAction::AgentOverview,
    ] {
        assert_eq!(reason_for(action), None, "{action}");
    }
}

#[gpui::test]
fn new_tabs_and_settings_pages_do_nothing_when_their_pane_has_closed(cx: &mut TestAppContext) {
    for name in ["New bash tab", "Settings: Keys"] {
        let mut window = WindowTester::open(SampleSetup::default(), cx);
        let source = open_named_tab("Work", &mut window);
        open_palette(&mut window);
        window.type_instead(name);
        close(source, &mut window);
        let before = window.workspace();

        window.press("enter");

        assert!(!window.is_on_screen(PALETTE), "{name}");
        assert_eq!(window.workspace(), before, "{name}");
        let has_settings = window.application.read_with(&*window.cx, |application, _| {
            application.settings_page().is_some()
        });
        assert!(!has_settings, "{name}");
    }
}
