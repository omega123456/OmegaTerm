use std::path::Path;
use std::sync::Arc;

use gpui::{TestAppContext, px, size};
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::project_commands::{
    ProjectCommand, ProjectCommandSource, ProjectCommandsAvailability, ProjectCommandsEvent,
    ProjectCommandsRequest, ProjectCommandsResult, ProjectCommandsSnapshot,
};
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::{Platform, ShellId};
use omegaterm_engine::contract::shortcuts::{KeyCombination, ShortcutAction};

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{running_event, waiting_event};
use crate::support::sample_project::{
    cargo_command, cargo_source, package_command, package_source,
};
use crate::support::window_tester::WindowTester;

use super::support::{
    PALETTE, ROWS, ReadProject, click_row, deliver, folder_of, open_project_filter, rows,
    selected_row, types_into_a_pane,
};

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

fn long_sources(folder: &Path) -> Vec<ProjectCommandSource> {
    let package_commands = (0..PACKAGE_COMMAND_COUNT)
        .map(|number| package_command(folder, &format!("script-{number:02}"), "node task.mjs"))
        .collect();
    let cargo_commands = (0..CARGO_COMMAND_COUNT)
        .map(|number| cargo_command(folder, &format!("alias-{number:02}"), "nextest run"))
        .collect();
    vec![
        package_source(folder, package_commands),
        cargo_source(folder, cargo_commands),
    ]
}

fn tall_window(cx: &mut TestAppContext) -> WindowTester<'_> {
    let window = WindowTester::open(SampleSetup::default(), cx);
    let tall = size(px(TALL_WINDOW_WIDTH), px(TALL_WINDOW_HEIGHT));
    window.cx.simulate_resize(tall);
    window.cx.run_until_parked();
    window
}

fn open_with(sources: Vec<ProjectCommandSource>, window: &mut WindowTester<'_>) {
    let pane = window.focused_pane();
    window.receive(waiting_event(pane));
    open_project_filter(window);
    deliver(ReadProject::with(sources), window);
}

fn command_with_arguments(folder: &Path) -> ProjectCommand {
    ProjectCommand {
        required_arguments: vec!["target".into()],
        insert_invocation: Some("just deploy ".into()),
        launch_invocation: None,
        ..package_command(folder, "deploy", "./deploy.sh")
    }
}

fn has_inserted(command: &str, window: &WindowTester<'_>) -> bool {
    window.has_sent(|request| match request {
        Request::ProjectCommands(ProjectCommandsRequest::Insert(insert)) => {
            insert.command == command
        }
        _ => false,
    })
}

fn has_launched(command: &str, window: &WindowTester<'_>) -> bool {
    window.has_sent(|request| match request {
        Request::ProjectCommands(ProjectCommandsRequest::OpenPane(launch)) => {
            launch.command == command
        }
        _ => false,
    })
}

#[gpui::test]
fn a_long_list_caps_its_height_has_a_scrollbar_and_reveals_the_last_row(cx: &mut TestAppContext) {
    let mut window = tall_window(cx);
    let folder = folder_of(window.focused_pane(), &window);

    open_with(long_sources(&folder), &mut window);

    let rows_bounds = window.place_of(ROWS);
    let height_difference = (rows_bounds.size.height - px(MOCKUP_LIST_HEIGHT)).abs();
    assert!(height_difference <= px(HEIGHT_TOLERANCE));
    assert_eq!(window.place_of(SCROLLBAR), rows_bounds);

    let last_row = format!("palette-row-{}", TOTAL_COMMANDS - 1);
    let first_top = window.place_of("palette-row-0").top();
    assert!(window.place_of(&last_row).bottom() > rows_bounds.bottom());

    window.press("end");
    let revealed = window.place_of(&last_row);
    assert!(revealed.top() >= rows_bounds.top() && revealed.bottom() <= rows_bounds.bottom());

    window.press("home");
    assert_eq!(window.place_of("palette-row-0").top(), first_top);
}

#[gpui::test]
fn a_short_list_shrinks_and_a_short_window_keeps_the_popup_and_its_footer_inside(
    cx: &mut TestAppContext,
) {
    let mut window = tall_window(cx);
    let folder = folder_of(window.focused_pane(), &window);
    let few_commands = vec![
        package_command(&folder, "dev", "vite"),
        package_command(&folder, "test", "vitest"),
    ];

    open_with(vec![package_source(&folder, few_commands)], &mut window);
    assert!(window.place_of(ROWS).size.height < px(SHORT_LIST_LIMIT));

    window.press("escape");
    let short = size(px(SHORT_WINDOW_WIDTH), px(SHORT_WINDOW_HEIGHT));
    window.cx.simulate_resize(short);
    window.cx.run_until_parked();
    open_with(long_sources(&folder), &mut window);

    assert!(window.place_of(PALETTE).bottom() <= px(SHORT_WINDOW_HEIGHT));
    assert!(window.place_of("palette-choose").bottom() <= px(SHORT_WINDOW_HEIGHT));
    assert!(window.place_of(ROWS).size.height < px(MOCKUP_LIST_HEIGHT));
}

#[gpui::test]
fn the_pane_menu_opens_the_project_filter_and_enter_only_inserts(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.split_to_the_right();
    let pane = window.focused_pane();
    let folder = folder_of(pane, &window);
    window.receive(waiting_event(pane));

    window.click(&format!("pane-more-{pane}"));
    window.choose_in_menu("Project commands…");
    assert!(window.is_on_screen(PALETTE));
    let commands = vec![
        package_command(&folder, "dev", "vite"),
        command_with_arguments(&folder),
    ];
    deliver(
        ReadProject::with(vec![package_source(&folder, commands)]),
        &mut window,
    );
    assert_eq!(rows(&mut window).len(), 2);

    window.press("down down enter");
    assert!(!window.is_on_screen(PALETTE));
    assert!(has_inserted("pnpm run dev", &window));
    assert!(!window.has_sent(types_into_a_pane));
}

#[gpui::test]
fn a_changed_split_key_launches_and_an_old_answer_is_ignored(cx: &mut TestAppContext) {
    let mut settings = Settings::default();
    let custom_split = KeyCombination::read("Cmd+Shift+L", Platform::Mac);
    settings.shortcuts[Platform::Mac].insert(ShortcutAction::SplitRight, custom_split);
    let setup = SampleSetup {
        settings,
        ..SampleSetup::default()
    };
    let mut window = WindowTester::open(setup, cx);
    let pane = window.focused_pane();
    let folder = folder_of(pane, &window);
    let sources = vec![package_source(
        &folder,
        vec![package_command(&folder, "dev", "vite")],
    )];
    window.receive(waiting_event(pane));
    open_project_filter(&mut window);
    let old_round = deliver(ReadProject::with(sources.clone()), &mut window);
    window.press("escape");

    open_project_filter(&mut window);
    let old_answer = ProjectCommandsSnapshot {
        pane,
        shell: ShellId::Zsh,
        folder: folder.clone(),
        project_root: folder.clone(),
        has_draft: false,
        availability: ProjectCommandsAvailability::Available(ProjectCommandsResult {
            sources: sources.clone(),
            notices: Vec::new(),
        }),
    };
    window.receive(Event::ProjectCommands(ProjectCommandsEvent::Read {
        round: old_round,
        snapshot: Arc::new(old_answer),
    }));
    assert_eq!(rows(&mut window), Vec::<String>::new());
    deliver(ReadProject::with(sources), &mut window);

    window.press("cmd-shift-l");
    assert!(!window.is_on_screen(PALETTE));
    assert!(has_launched("pnpm run dev", &window));
    assert_eq!(window.shown_tab().splits.pane_ids().len(), 2);
}

#[gpui::test]
fn a_busy_pane_still_offers_a_new_tab(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    let folder = folder_of(pane, &window);
    let commands = vec![package_command(&folder, "dev", "vite")];
    window.receive(running_event(pane, "cargo test"));
    open_project_filter(&mut window);
    deliver(
        ReadProject::with(vec![package_source(&folder, commands)]),
        &mut window,
    );

    window.press("enter");
    assert!(window.is_on_screen(PALETTE));
    window.press("cmd-enter");
    assert!(!window.is_on_screen(PALETTE));
    assert!(has_launched("pnpm run dev", &window));
    assert!(!has_inserted("pnpm run dev", &window));
}

#[gpui::test]
fn a_command_that_takes_arguments_can_only_be_inserted(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let folder = folder_of(window.focused_pane(), &window);
    let commands = vec![command_with_arguments(&folder)];

    open_with(vec![package_source(&folder, commands)], &mut window);
    assert!(!window.is_on_screen("project-command-new-tab"));
    window.press("cmd-enter");
    assert!(window.is_on_screen(PALETTE));
    window.press("enter");

    assert!(!window.is_on_screen(PALETTE));
    assert!(has_inserted("just deploy ", &window));
}

#[gpui::test]
fn a_small_pane_can_not_be_split_for_a_command(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.cx.simulate_resize(size(px(420.0), px(280.0)));
    window.cx.run_until_parked();
    window.split_to_the_right();
    window.split_to_the_right();
    let count_before = window.shown_tab().splits.pane_ids().len();
    let folder = folder_of(window.focused_pane(), &window);
    let commands = vec![package_command(&folder, "dev", "vite")];

    open_with(vec![package_source(&folder, commands)], &mut window);
    window.press("cmd-d");

    assert!(window.is_on_screen(PALETTE));
    assert_eq!(window.shown_tab().splits.pane_ids().len(), count_before);
}

#[gpui::test]
fn a_click_only_selects_a_command_and_the_footer_uses_it(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let folder = folder_of(window.focused_pane(), &window);
    let commands = vec![
        package_command(&folder, "dev", "vite"),
        package_command(&folder, "test", "vitest"),
    ];
    open_with(vec![package_source(&folder, commands)], &mut window);

    click_row("test", &mut window);
    assert_eq!(
        selected_row(&mut window).as_deref(),
        Some("test, package.json")
    );
    assert!(!has_inserted("pnpm run test", &window));

    window.click("palette-choose");
    assert!(!window.is_on_screen(PALETTE));
    assert!(has_inserted("pnpm run test", &window));
}
