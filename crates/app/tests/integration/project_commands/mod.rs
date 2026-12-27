use std::path::Path;
use std::sync::Arc;

use gpui::{TestAppContext, px, size};
use omegaterm_engine::contract::activity::PaneActivity;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::project_commands::{
    PackageManager, ProjectCommand, ProjectCommandSource, ProjectCommandSourceKind,
    ProjectCommandsAvailability, ProjectCommandsEvent, ProjectCommandsRequest,
    ProjectCommandsResult, ProjectCommandsSnapshot, SourcePlacement, ToolAvailability,
};
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

const PALETTE: &str = "project-commands-list";
const ROWS: &str = "project-commands-rows";
const SCROLLBAR: &str = "scrollbar-overlay";
const PACKAGE_COMMAND_COUNT: usize = 26;
const CARGO_COMMAND_COUNT: usize = 5;
const TOTAL_COMMANDS: usize = PACKAGE_COMMAND_COUNT + CARGO_COMMAND_COUNT;
const SHORT_LIST_LIMIT: f32 = 250.0;
const MOCKUP_LIST_HEIGHT: f32 = 310.0;
const HEIGHT_TOLERANCE: f32 = 2.0;
const TALL_WINDOW_WIDTH: f32 = 1100.0;
const TALL_WINDOW_HEIGHT: f32 = 900.0;
const SHORT_WINDOW_WIDTH: f32 = 720.0;
const SHORT_WINDOW_HEIGHT: f32 = 340.0;

fn package_command(folder: &Path, name: String) -> ProjectCommand {
    let invocation = format!("pnpm run {name}");
    ProjectCommand {
        name,
        is_safe_name: true,
        source_file: folder.join("package.json"),
        source_label: "package.json".into(),
        working_folder: folder.to_path_buf(),
        source_kind: ProjectCommandSourceKind::PackageJson(PackageManager::Pnpm),
        placement: SourcePlacement::CurrentFolder,
        subtitle: Some("node scripts/task.mjs".into()),
        definition: Some("node scripts/task.mjs".into()),
        before_hook: None,
        after_hook: None,
        required_arguments: Vec::new(),
        insert_invocation: Some(invocation.clone()),
        insert_disabled_reason: None,
        launch_invocation: Some(invocation),
        tool_availability: ToolAvailability::Available,
    }
}

fn cargo_command(folder: &Path, name: String) -> ProjectCommand {
    let invocation = format!("cargo {name}");
    ProjectCommand {
        name,
        is_safe_name: true,
        source_file: folder.join(".cargo/config.toml"),
        source_label: ".cargo/config.toml".into(),
        working_folder: folder.to_path_buf(),
        source_kind: ProjectCommandSourceKind::CargoConfig,
        placement: SourcePlacement::CurrentFolder,
        subtitle: Some("nextest run --workspace".into()),
        definition: Some("cargo nextest run --workspace".into()),
        before_hook: None,
        after_hook: None,
        required_arguments: Vec::new(),
        insert_invocation: Some(invocation.clone()),
        insert_disabled_reason: None,
        launch_invocation: Some(invocation),
        tool_availability: ToolAvailability::Available,
    }
}

fn deliver_sources(window: &mut WindowTester<'_>, sources: Vec<ProjectCommandSource>) {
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
    let snapshot = ProjectCommandsSnapshot {
        pane,
        shell,
        folder: folder.clone(),
        project_root: folder,
        has_draft: false,
        availability: ProjectCommandsAvailability::Available(ProjectCommandsResult {
            sources,
            notices: Vec::new(),
        }),
    };
    window.receive(Event::ProjectCommands(ProjectCommandsEvent::Read {
        round,
        snapshot: Arc::new(snapshot),
    }));
}

fn long_sources(folder: &Path) -> Vec<ProjectCommandSource> {
    let package_commands = (0..PACKAGE_COMMAND_COUNT)
        .map(|number| package_command(folder, format!("script-{number:02}")))
        .collect();
    let cargo_commands = (0..CARGO_COMMAND_COUNT)
        .map(|number| cargo_command(folder, format!("alias-{number:02}")))
        .collect();
    vec![
        ProjectCommandSource {
            file: folder.join("package.json"),
            label: "package.json".into(),
            working_folder: folder.to_path_buf(),
            kind: ProjectCommandSourceKind::PackageJson(PackageManager::Pnpm),
            placement: SourcePlacement::CurrentFolder,
            notices: Vec::new(),
            commands: package_commands,
        },
        ProjectCommandSource {
            file: folder.join(".cargo/config.toml"),
            label: ".cargo/config.toml".into(),
            working_folder: folder.to_path_buf(),
            kind: ProjectCommandSourceKind::CargoConfig,
            placement: SourcePlacement::CurrentFolder,
            notices: Vec::new(),
            commands: cargo_commands,
        },
    ]
}

fn open_palette(window: &mut WindowTester<'_>, sources: Vec<ProjectCommandSource>) {
    let pane = window.focused_pane();
    window.receive(Event::Pane {
        pane,
        event: PaneEvent::ActivityChanged(PaneActivity::WaitingForCommand),
    });
    window.press_shortcut(ShortcutAction::ProjectCommands);
    deliver_sources(window, sources);
}

#[gpui::test]
fn long_command_list_caps_height_attaches_scrollbar_and_reveals_last_section_row(
    cx: &mut TestAppContext,
) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window
        .cx
        .simulate_resize(size(px(TALL_WINDOW_WIDTH), px(TALL_WINDOW_HEIGHT)));
    window.cx.run_until_parked();
    let folder = window
        .workspace()
        .pane(window.focused_pane())
        .unwrap()
        .folder
        .clone();

    open_palette(&mut window, long_sources(&folder));

    let rows_bounds = window.place_of(ROWS);
    let scrollbar_bounds = window.place_of(SCROLLBAR);
    assert!(
        (rows_bounds.size.height - px(MOCKUP_LIST_HEIGHT)).abs() <= px(HEIGHT_TOLERANCE),
        "expected list height near {MOCKUP_LIST_HEIGHT}, got {:?}",
        rows_bounds.size.height
    );
    assert_eq!(scrollbar_bounds, rows_bounds);

    let first_row_selector = "project-command-row-0";
    let last_row_selector = format!("project-command-row-{}", TOTAL_COMMANDS - 1);
    let initial_first_top = window.place_of(first_row_selector).top();
    let initial_last_bottom = window.place_of(&last_row_selector).bottom();
    assert!(initial_last_bottom > rows_bounds.bottom());

    window.press("end");
    let scrolled_last = window.place_of(&last_row_selector);
    assert!(
        scrolled_last.top() >= rows_bounds.top() && scrolled_last.bottom() <= rows_bounds.bottom(),
        "expected last row {scrolled_last:?} inside list {rows_bounds:?}"
    );

    window.press("home");
    let returned_first_top = window.place_of(first_row_selector).top();
    assert_eq!(returned_first_top, initial_first_top);
}

#[gpui::test]
fn short_command_list_shrinks_to_content_and_short_window_keeps_palette_inside(
    cx: &mut TestAppContext,
) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window
        .cx
        .simulate_resize(size(px(TALL_WINDOW_WIDTH), px(TALL_WINDOW_HEIGHT)));
    window.cx.run_until_parked();
    let folder = window
        .workspace()
        .pane(window.focused_pane())
        .unwrap()
        .folder
        .clone();
    let short_sources = vec![ProjectCommandSource {
        file: folder.join("package.json"),
        label: "package.json".into(),
        working_folder: folder.clone(),
        kind: ProjectCommandSourceKind::PackageJson(PackageManager::Pnpm),
        placement: SourcePlacement::CurrentFolder,
        notices: Vec::new(),
        commands: vec![
            package_command(&folder, "dev".into()),
            package_command(&folder, "test".into()),
        ],
    }];

    open_palette(&mut window, short_sources);
    let short_rows_height = window.place_of(ROWS).size.height;
    assert!(
        short_rows_height < px(SHORT_LIST_LIMIT),
        "expected short list to shrink below {SHORT_LIST_LIMIT}, got {short_rows_height:?}"
    );

    window.press("escape");
    window
        .cx
        .simulate_resize(size(px(SHORT_WINDOW_WIDTH), px(SHORT_WINDOW_HEIGHT)));
    window.cx.run_until_parked();

    open_palette(&mut window, long_sources(&folder));
    let palette_bounds = window.place_of(PALETTE);
    let rows_bounds = window.place_of(ROWS);
    assert!(
        palette_bounds.bottom() <= px(SHORT_WINDOW_HEIGHT),
        "expected palette {palette_bounds:?} to stay inside {SHORT_WINDOW_HEIGHT}px window"
    );
    assert!(
        rows_bounds.size.height < px(MOCKUP_LIST_HEIGHT),
        "expected list {rows_bounds:?} to shrink in short window"
    );
}
