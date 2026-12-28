use gpui::TestAppContext;
use omegaterm_app::application::events::MenuKind;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::project_commands::ProjectCommandsRequest;
use omegaterm_engine::contract::remote::ServerSplit;
use omegaterm_engine::contract::requests::{Request, ServerPaneLaunch};
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::background_agents::sample_offers::receive_one_agent;
use crate::command_palette::support::{
    ReadProject, deliver, folder_of, open_palette, open_project_filter, run, search_and_choose,
};
use crate::stored_layouts::support::{open_row, saved};
use crate::support::events_elsewhere::{
    FOLDER_ON_SERVER, log_in, login_to, split_event, window_on,
};
use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::waiting_event;
use crate::support::sample_project::{package_command, package_source};
use crate::support::window_tester::WindowTester;

use super::worktrees::support::{
    answer_with, finish_creation, main_checkout, note_of, overview, repository_event,
    worktree_folder,
};

const SERVER: &str = "web1";
const NOT_REPEATABLE: &str = "This login can't be repeated, so the new pane is on this computer.";
const NO_ROOM: &str = "There is no room for another pane";
const USUAL_SPLITS: [ShortcutAction; 2] = [ShortcutAction::SplitRight, ShortcutAction::SplitDown];

fn started_panes(requests: &[Request]) -> Vec<PaneId> {
    requests
        .iter()
        .filter_map(|request| match request {
            Request::OpenPane { launch, .. } => Some(launch.pane),
            Request::OpenPaneOnServer(wanted) => Some(wanted.launch.pane),
            Request::ProjectCommands(ProjectCommandsRequest::OpenPane(wanted)) => {
                Some(wanted.launch.pane)
            }
            _ => None,
        })
        .collect()
}

fn logins(requests: &[Request]) -> Vec<ServerPaneLaunch> {
    requests
        .iter()
        .filter_map(|request| match request {
            Request::OpenPaneOnServer(wanted) => Some(wanted.clone()),
            _ => None,
        })
        .collect()
}

struct Watched<'window, 'test> {
    window: &'window mut WindowTester<'test>,
    earlier_requests: usize,
}

impl<'window, 'test> Watched<'window, 'test> {
    fn from_now_on(window: &'window mut WindowTester<'test>) -> Self {
        let earlier_requests = window.requests.all().len();
        Self {
            window,
            earlier_requests,
        }
    }

    fn requests(&self) -> Vec<Request> {
        self.window.requests.all().split_off(self.earlier_requests)
    }

    fn assert_starts_one_pane_without_a_login(&self) {
        let requests = self.requests();
        assert_eq!(started_panes(&requests).len(), 1);
        assert_eq!(logins(&requests), []);
    }
}

fn sample_on(platform: Platform) -> SampleSetup {
    SampleSetup {
        platform,
        ..SampleSetup::default()
    }
}

#[gpui::test]
fn a_usual_split_on_a_server_asks_once_for_a_pane_that_logs_in(cx: &mut TestAppContext) {
    for platform in [Platform::Mac, Platform::Windows] {
        for split in USUAL_SPLITS {
            let mut window = WindowTester::open(sample_on(platform), cx);
            log_in(&mut window, SERVER);
            let source = window.focused_pane();
            let watched = Watched::from_now_on(&mut window);

            watched.window.press_shortcut(split);

            let requests = watched.requests();
            let fresh = watched.window.focused_pane();
            assert_ne!(fresh, source);
            assert_eq!(started_panes(&requests), [fresh]);
            let wanted = &logins(&requests)[0];
            assert_eq!(wanted.login, login_to(SERVER));
            let local_folder = folder_of(source, watched.window);
            assert_eq!(wanted.launch.folder, local_folder);
            assert_eq!(wanted.launch.first_command, None);
        }
    }
}

#[gpui::test]
fn every_way_to_split_asks_once_for_a_login(cx: &mut TestAppContext) {
    let ways: [fn(&mut WindowTester<'_>); 4] = [
        |window| window.click("split_right"),
        |window| window.click(&format!("split_right-{}", window.focused_pane())),
        |window| {
            window.click(&format!("pane-more-{}", window.focused_pane()));
            window.choose_in_menu("Split right on web1");
        },
        |window| {
            window.press_shortcut(ShortcutAction::CommandPalette);
            window.type_instead("split right");
            window.press("enter");
        },
    ];
    for split in ways {
        let mut window = window_on(SERVER, cx);
        let source = window.focused_pane();
        window.split_to_the_right();
        window.change(|application, cx| application.focus_pane(source, cx));
        let watched = Watched::from_now_on(&mut window);

        split(watched.window);

        let requests = watched.requests();
        assert_eq!(started_panes(&requests).len(), 1);
        assert_eq!(logins(&requests).len(), 1);
    }
}

const WAYS_TO_CHOOSE: [fn(ShortcutAction, &mut WindowTester<'_>); 3] =
    [run, choose_in_the_pane_menu, choose_in_the_palette];

fn choose_in_the_pane_menu(split: ShortcutAction, window: &mut WindowTester<'_>) {
    window.open_menu(MenuKind::Pane(window.focused_pane()));
    window.choose_in_menu(split.label());
}

fn choose_in_the_palette(split: ShortcutAction, window: &mut WindowTester<'_>) {
    open_palette(window);
    search_and_choose(split.label(), window);
}

#[gpui::test]
fn the_other_splits_open_one_pane_on_this_computer(cx: &mut TestAppContext) {
    for split in [
        ShortcutAction::SplitRightHere,
        ShortcutAction::SplitDownHere,
    ] {
        for choose in WAYS_TO_CHOOSE {
            let mut window = window_on(SERVER, cx);
            let watched = Watched::from_now_on(&mut window);

            choose(split, watched.window);

            watched.assert_starts_one_pane_without_a_login();
            assert_eq!(note_of(watched.window), None);
        }
    }
}

#[gpui::test]
fn a_login_that_can_not_be_repeated_splits_here_and_says_so(cx: &mut TestAppContext) {
    let mut window = window_on(SERVER, cx);
    let pane = window.focused_pane();
    window.receive(split_event(pane, Some(ServerSplit::NotRepeatable)));
    let watched = Watched::from_now_on(&mut window);

    watched.window.split_to_the_right();

    watched.assert_starts_one_pane_without_a_login();
    assert_eq!(note_of(watched.window).as_deref(), Some(NOT_REPEATABLE));
}

#[gpui::test]
fn a_split_without_a_login_stays_here_without_a_note(cx: &mut TestAppContext) {
    let mut window = window_on(SERVER, cx);
    let pane = window.focused_pane();
    window.receive(split_event(pane, None));
    let watched = Watched::from_now_on(&mut window);

    watched.window.split_to_the_right();

    watched.assert_starts_one_pane_without_a_login();
    assert_eq!(note_of(watched.window), None);
}

#[gpui::test]
fn a_split_without_room_asks_for_nothing(cx: &mut TestAppContext) {
    for split in [
        ServerSplit::Repeats(login_to(SERVER)),
        ServerSplit::NotRepeatable,
    ] {
        let mut window = WindowTester::open(SampleSetup::default(), cx);
        window.split_to_the_right();
        window.split_to_the_right();
        let narrow = window.focused_pane();
        window.receive(split_event(narrow, Some(split)));
        let watched = Watched::from_now_on(&mut window);

        watched.window.split_to_the_right();

        assert_eq!(started_panes(&watched.requests()), []);
        assert_eq!(note_of(watched.window).as_deref(), Some(NO_ROOM));
    }
}

#[gpui::test]
fn new_and_duplicated_tabs_never_log_in(cx: &mut TestAppContext) {
    for action in [ShortcutAction::NewTerminal, ShortcutAction::DuplicateTab] {
        let mut window = window_on(SERVER, cx);
        let watched = Watched::from_now_on(&mut window);

        watched.window.press_shortcut(action);

        watched.assert_starts_one_pane_without_a_login();
    }
}

#[gpui::test]
fn a_reopened_pane_never_logs_in(cx: &mut TestAppContext) {
    for close in [ShortcutAction::ClosePane, ShortcutAction::CloseTab] {
        let mut window = window_on(SERVER, cx);
        window.change(Application::open_default_tab);
        log_in(&mut window, SERVER);
        window.press_shortcut(close);
        let watched = Watched::from_now_on(&mut window);

        watched.window.press_shortcut(ShortcutAction::ReopenClosed);

        watched.assert_starts_one_pane_without_a_login();
    }
}

fn split_on_a_server(cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = window_on(SERVER, cx);
    window.split_to_the_right();
    log_in(&mut window, SERVER);
    window
}

#[gpui::test]
fn a_restart_and_a_loaded_layout_never_log_in(cx: &mut TestAppContext) {
    let layout = split_on_a_server(cx).workspace().layout().clone();
    let setup = SampleSetup {
        layout: layout.clone(),
        ..SampleSetup::default()
    };
    let restarted = WindowTester::open(setup, cx);
    let requests = restarted.requests.all();
    assert_eq!(started_panes(&requests).len(), 2);
    assert_eq!(logins(&requests), []);

    let mut window = window_on(SERVER, cx);
    let review = saved("review", layout);
    window.receive(Event::LayoutsChanged(vec![review]));
    window.click("show_layouts");
    open_row(&mut window, "review");
    let watched = Watched::from_now_on(&mut window);
    watched.window.click("load-layout");
    let requests = watched.requests();
    assert_eq!(started_panes(&requests).len(), 2);
    assert_eq!(logins(&requests), []);
}

#[gpui::test]
fn a_split_in_a_worktree_never_logs_in(cx: &mut TestAppContext) {
    let mut window = window_on(SERVER, cx);
    let pane = window.focused_pane();
    window.receive(repository_event(pane, main_checkout()));
    let watched = Watched::from_now_on(&mut window);

    run(ShortcutAction::SplitRightInWorktree, watched.window);
    answer_with(watched.window, overview());
    watched.window.press("enter");
    finish_creation(watched.window, worktree_folder("fresh"));

    watched.assert_starts_one_pane_without_a_login();
}

#[gpui::test]
fn a_split_that_runs_a_project_command_never_logs_in(cx: &mut TestAppContext) {
    let mut window = window_on(SERVER, cx);
    let pane = window.focused_pane();
    window.receive(waiting_event(pane));
    let folder = folder_of(pane, &window);
    let commands = vec![package_command(&folder, "dev", "vite")];
    open_project_filter(&mut window);
    let project = ReadProject::with(vec![package_source(&folder, commands)]);
    deliver(project, &mut window);
    let watched = Watched::from_now_on(&mut window);

    watched.window.split_to_the_right();

    watched.assert_starts_one_pane_without_a_login();
}

#[gpui::test]
fn a_pane_for_an_agent_never_logs_in(cx: &mut TestAppContext) {
    let mut window = window_on(SERVER, cx);
    receive_one_agent(&mut window);
    let watched = Watched::from_now_on(&mut window);

    watched.window.click("place-below_starter");

    watched.assert_starts_one_pane_without_a_login();
}

#[gpui::test]
fn the_login_is_told_only_to_the_engine_that_opens_the_pane(cx: &mut TestAppContext) {
    let mut window = split_on_a_server(cx);
    window.press_shortcut(ShortcutAction::ClosePane);
    window.change(Application::take_snapshot);

    let requests = window.requests.all();
    let others: Vec<String> = requests
        .iter()
        .filter(|request| !matches!(request, Request::OpenPaneOnServer(_)))
        .map(|request| format!("{request:?}"))
        .collect();

    assert!(others.iter().any(|request| request.contains("SaveLayout")));
    for private in ["ssh -J", FOLDER_ON_SERVER] {
        assert!(!others.iter().any(|request| request.contains(private)));
        assert!(!format!("{:?}", window.workspace()).contains(private));
    }
}
