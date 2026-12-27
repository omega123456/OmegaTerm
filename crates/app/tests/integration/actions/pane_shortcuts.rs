use std::path::Path;
use std::sync::Arc;

use gpui::{TestAppContext, px, size};
use omegaterm_app::actions::{PaneShortcut, run_in_pane, run_shortcut};
use omegaterm_engine::contract::activity::{PaneActivity, RunningCommand};
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::layout::{SplitDirection, SplitTree};
use omegaterm_engine::contract::project_commands::{
    PackageManager, ProjectCommand, ProjectCommandSource, ProjectCommandSourceKind,
    ProjectCommandsAvailability, ProjectCommandsEvent, ProjectCommandsRequest,
    ProjectCommandsResult, ProjectCommandsRound, ProjectCommandsSnapshot, SourcePlacement,
    ToolAvailability,
};
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::{Platform, ShellId};
use omegaterm_engine::contract::shortcuts::{KeyCombination, ShortcutAction};

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

#[gpui::test]
fn every_pane_shortcut_works_on_a_mac(cx: &mut TestAppContext) {
    use_every_pane_shortcut(Platform::Mac, cx);
}

#[gpui::test]
fn every_pane_shortcut_works_on_windows(cx: &mut TestAppContext) {
    use_every_pane_shortcut(Platform::Windows, cx);
}

fn use_every_pane_shortcut(platform: Platform, cx: &mut TestAppContext) {
    let setup = SampleSetup {
        platform,
        ..SampleSetup::default()
    };
    let mut window = WindowTester::open(setup, cx);
    split_in_both_directions(&mut window);
    move_the_keyboard(&mut window);
    move_the_dividers(&mut window);
    zoom_and_back(&mut window);
    window.press_shortcut(ShortcutAction::ClosePane);
    assert_eq!(window.shown_tab().splits.pane_ids().len(), 2);
}

fn split_in_both_directions(window: &mut WindowTester<'_>) {
    window.press_shortcut(ShortcutAction::SplitRight);
    assert_eq!(outer_direction(window), SplitDirection::SideBySide);

    window.press_shortcut(ShortcutAction::SplitDown);
    assert_eq!(window.shown_tab().splits.pane_ids().len(), 3);
}

fn move_the_keyboard(window: &mut WindowTester<'_>) {
    let panes = window.shown_tab().splits.pane_ids();
    let steps = [
        (ShortcutAction::FocusUp, panes[1]),
        (ShortcutAction::FocusDown, panes[2]),
        (ShortcutAction::FocusLeft, panes[0]),
        (ShortcutAction::FocusRight, panes[1]),
    ];
    for (action, expected_pane) in steps {
        window.press_shortcut(action);
        assert_eq!(window.focused_pane(), expected_pane, "{action}");
    }
}

fn move_the_dividers(window: &mut WindowTester<'_>) {
    let start = window.shown_tab().splits;
    for (there, back) in [
        (ShortcutAction::ResizeLeft, ShortcutAction::ResizeRight),
        (ShortcutAction::ResizeUp, ShortcutAction::ResizeDown),
    ] {
        window.press_shortcut(there);
        assert!(
            !window.shown_tab().splits.has_same_layout_as(&start),
            "{there}"
        );
        window.press_shortcut(back);
    }
    window.press_shortcut(ShortcutAction::ResizeLeft);
    window.press_shortcut(ShortcutAction::EqualPanes);
    let equal = window.shown_tab().splits;
    assert!(equal.has_same_layout_as(&equal.with_equal_panes()));
}

fn zoom_and_back(window: &mut WindowTester<'_>) {
    let pane = window.focused_pane();
    window.press_shortcut(ShortcutAction::Zoom);
    assert_eq!(window.shown_tab().zoomed_pane, Some(pane));
    window.press_shortcut(ShortcutAction::Zoom);
    assert_eq!(window.shown_tab().zoomed_pane, None);
}

#[gpui::test]
fn dispatching_a_retired_shortcut_does_not_open_a_pane_or_move_focus(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    window.split_to_the_right();
    let before = window.workspace();
    let requests = window.requests.all();

    for action in [ShortcutAction::DuplicatePane, ShortcutAction::NewAgent] {
        window.change(|application, cx| run_shortcut(application, action, cx));
        window
            .change(|application, cx| run_in_pane(application, PaneShortcut { pane, action }, cx));

        assert_eq!(window.workspace(), before);
        assert_eq!(window.requests.all(), requests);
    }
}

#[gpui::test]
fn the_pane_menu_splits_its_own_shell_and_has_no_duplicate(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.change(|application, cx| application.open_tab(&ShellId::Fish, cx));
    let source = window.focused_pane();
    window.split_to_the_right();

    window.click(&format!("pane-more-{source}"));
    assert!(window.is_menu_open("Pane"));
    assert!(window.accessible("MenuItem", "Duplicate").is_none());
    window.choose_in_menu("Split down");

    let fresh = window.focused_pane();
    assert_ne!(source, fresh);
    assert_eq!(window.shown_tab().splits.pane_ids().len(), 3);
    assert!(window.has_sent(|request| match request {
        Request::OpenPane { launch, .. } if launch.pane == fresh => launch.shell == ShellId::Fish,
        _ => false,
    }));
}

fn outer_direction(window: &WindowTester<'_>) -> SplitDirection {
    let SplitTree::Split(split) = window.shown_tab().splits else {
        panic!("the tab has only one pane");
    };
    split.direction
}

const PROJECT_COMMANDS_LIST: &str = "project-commands-list";

fn sample_command(name: &str, folder: &Path, required_arguments: Vec<String>) -> ProjectCommand {
    let has_args = !required_arguments.is_empty();
    let insert = match has_args {
        true => format!("just {name} "),
        false => format!("pnpm run {name}"),
    };
    let launch = (!has_args).then(|| format!("pnpm run {name}"));
    let kind = match has_args {
        true => ProjectCommandSourceKind::Justfile,
        false => ProjectCommandSourceKind::PackageJson(PackageManager::Pnpm),
    };
    ProjectCommand {
        name: name.into(),
        is_safe_name: true,
        source_file: folder.join("package.json"),
        source_label: "package.json".into(),
        working_folder: folder.to_path_buf(),
        source_kind: kind,
        placement: SourcePlacement::CurrentFolder,
        subtitle: Some("vite".into()),
        definition: Some("vite".into()),
        before_hook: None,
        after_hook: None,
        required_arguments,
        insert_invocation: Some(insert),
        insert_disabled_reason: None,
        launch_invocation: launch,
        tool_availability: ToolAvailability::Available,
    }
}

fn deliver_commands(
    window: &mut WindowTester<'_>,
    commands: Vec<ProjectCommand>,
    has_draft: bool,
) -> ProjectCommandsRound {
    let (round, pane, shell, folder) = window
        .requests
        .all()
        .into_iter()
        .rev()
        .find_map(|request| match request {
            Request::ProjectCommands(ProjectCommandsRequest::Read(query)) => {
                Some((query.round, query.pane, query.shell, query.folder))
            }
            _ => None,
        })
        .expect("project commands read request");
    let source = ProjectCommandSource {
        file: folder.join("package.json"),
        label: "package.json".into(),
        working_folder: folder.clone(),
        kind: ProjectCommandSourceKind::PackageJson(PackageManager::Pnpm),
        placement: SourcePlacement::CurrentFolder,
        notices: Vec::new(),
        commands,
    };
    let snapshot = ProjectCommandsSnapshot {
        pane,
        shell,
        folder: folder.clone(),
        project_root: folder,
        has_draft,
        availability: ProjectCommandsAvailability::Available(ProjectCommandsResult {
            sources: vec![source],
            notices: Vec::new(),
        }),
    };
    window.receive(Event::ProjectCommands(ProjectCommandsEvent::Read {
        round,
        snapshot: Arc::new(snapshot),
    }));
    round
}

fn make_waiting(
    window: &mut WindowTester<'_>,
    pane: omegaterm_engine::contract::identifiers::PaneId,
) {
    window.receive(Event::Pane {
        pane,
        event: PaneEvent::ActivityChanged(PaneActivity::WaitingForCommand),
    });
}

#[gpui::test]
fn project_commands_opens_from_menu_and_inserts_or_launches_with_remapped_keys(
    cx: &mut TestAppContext,
) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.split_to_the_right();
    let pane = window.focused_pane();
    make_waiting(&mut window, pane);
    let folder = window.workspace().pane(pane).unwrap().folder.clone();

    window.click(&format!("pane-more-{pane}"));
    assert!(window.is_menu_open("Pane"));
    window.choose_in_menu("Project commands…");
    assert!(window.is_on_screen(PROJECT_COMMANDS_LIST));

    let commands = vec![
        sample_command("dev", &folder, Vec::new()),
        sample_command("deploy", &folder, vec!["target".into()]),
    ];
    let round = deliver_commands(&mut window, commands.clone(), false);

    window.press("down");
    window.press("down");
    window.press("enter");
    assert!(!window.is_on_screen(PROJECT_COMMANDS_LIST));
    assert!(window.has_sent(|request| matches!(
        request,
        Request::ProjectCommands(ProjectCommandsRequest::Insert(insert))
            if insert.pane == pane && insert.command == "pnpm run dev"
    )));
    assert!(!window.has_sent(|request| matches!(
        request,
        Request::Pane {
            request: omegaterm_engine::contract::requests::PaneRequest::PressKey(press),
            ..
        } if press.action != omegaterm_engine::contract::input::KeyAction::Release
    )));

    let mut settings = Settings::default();
    let custom_split = KeyCombination::read("Cmd+Shift+L", Platform::Mac).unwrap();
    settings.shortcuts[Platform::Mac].insert(ShortcutAction::SplitRight, Some(custom_split));
    window.receive(Event::SettingsChanged(Arc::new(settings)));

    window.press_shortcut(ShortcutAction::ProjectCommands);
    let stale_snapshot = ProjectCommandsSnapshot {
        pane,
        shell: ShellId::Zsh,
        folder: folder.clone(),
        project_root: folder.clone(),
        has_draft: false,
        availability: ProjectCommandsAvailability::Available(ProjectCommandsResult::default()),
    };
    window.receive(Event::ProjectCommands(ProjectCommandsEvent::Read {
        round,
        snapshot: Arc::new(stale_snapshot),
    }));
    assert!(window.is_on_screen(PROJECT_COMMANDS_LIST));
    deliver_commands(&mut window, commands, false);

    window.press("cmd-shift-l");
    assert!(!window.is_on_screen(PROJECT_COMMANDS_LIST));
    assert!(window.has_sent(|request| matches!(
        request,
        Request::ProjectCommands(ProjectCommandsRequest::OpenPane(launched))
            if launched.command == "pnpm run dev" && launched.expected_folder == folder
    )));
}

#[gpui::test]
fn project_commands_respects_busy_panes_drafts_required_arguments_and_small_splits(
    cx: &mut TestAppContext,
) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    let folder = window.workspace().pane(pane).unwrap().folder.clone();

    window.receive(Event::Pane {
        pane,
        event: PaneEvent::ActivityChanged(PaneActivity::Running(RunningCommand {
            text: Some("cargo test".into()),
            started: std::time::Instant::now(),
        })),
    });
    window.press_shortcut(ShortcutAction::ProjectCommands);
    deliver_commands(
        &mut window,
        vec![sample_command("dev", &folder, Vec::new())],
        false,
    );
    window.press("enter");
    assert!(window.is_on_screen(PROJECT_COMMANDS_LIST));
    window.press("cmd-enter");
    assert!(!window.is_on_screen(PROJECT_COMMANDS_LIST));
    assert!(window.has_sent(|request| matches!(
        request,
        Request::ProjectCommands(ProjectCommandsRequest::OpenPane(launched))
            if launched.command == "pnpm run dev"
    )));

    let fresh_pane = window.focused_pane();
    make_waiting(&mut window, fresh_pane);
    window.press_shortcut(ShortcutAction::ProjectCommands);
    deliver_commands(
        &mut window,
        vec![sample_command("deploy", &folder, vec!["env".into()])],
        false,
    );
    window.press("cmd-enter");
    assert!(window.is_on_screen(PROJECT_COMMANDS_LIST));
    window.press("enter");
    assert!(!window.is_on_screen(PROJECT_COMMANDS_LIST));
    assert!(window.has_sent(|request| matches!(
        request,
        Request::ProjectCommands(ProjectCommandsRequest::Insert(insert))
            if insert.pane == fresh_pane && insert.command == "just deploy "
    )));

    window.press_shortcut(ShortcutAction::ProjectCommands);
    deliver_commands(
        &mut window,
        vec![sample_command("dev", &folder, Vec::new())],
        true,
    );
    window.press("enter");
    assert!(window.is_on_screen(PROJECT_COMMANDS_LIST));
    window.press("escape");
    assert!(!window.is_on_screen(PROJECT_COMMANDS_LIST));
}

#[gpui::test]
fn project_commands_disables_small_splits_and_clears_query_before_closing(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.cx.simulate_resize(size(px(420.0), px(280.0)));
    window.cx.run_until_parked();
    window.split_to_the_right();
    window.split_to_the_right();
    let count_before = window.shown_tab().splits.pane_ids().len();
    let pane = window.focused_pane();
    make_waiting(&mut window, pane);
    let folder = window.workspace().pane(pane).unwrap().folder.clone();

    window.press_shortcut(ShortcutAction::ProjectCommands);
    deliver_commands(
        &mut window,
        vec![
            sample_command("dev", &folder, Vec::new()),
            sample_command("check", &folder, Vec::new()),
        ],
        false,
    );
    window.press("cmd-d");
    assert!(window.is_on_screen(PROJECT_COMMANDS_LIST));
    assert_eq!(window.shown_tab().splits.pane_ids().len(), count_before);

    window.type_instead("check");
    window.press("escape");
    assert!(window.is_on_screen(PROJECT_COMMANDS_LIST));
    window.press("escape");
    assert!(!window.is_on_screen(PROJECT_COMMANDS_LIST));
}
