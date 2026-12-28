use gpui::TestAppContext;
use omegaterm_engine::contract::project_commands::{
    ProjectCommandsAvailability, ProjectCommandsRequest, UnavailableReason,
};
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::shells::{Platform, ShellId};
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::server_event;
use crate::support::sample_project::{package_command, package_source};
use crate::support::window_tester::WindowTester;

use super::support::{
    PALETTE, ReadProject, SEARCH, deliver, folder_of, has_text, names, open_named_tab,
    open_palette, open_project_filter, rename_shown_tab, run, search_and_choose, selected_row,
};

const FILTERS: [&str; 4] = ["All", "Project", "Panes", "Actions"];

fn chosen_filter(window: &mut WindowTester<'_>) -> String {
    let elements = window.accessible_elements();
    let chosen = elements.iter().find(|element| {
        element.id().contains("palette-filter-") && *element.state("selected") == true
    });
    let label = chosen.unwrap().label();
    label.split(", ").next().unwrap().to_owned()
}

fn window_with_a_project(cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    rename_shown_tab("Notes", &mut window);
    open_named_tab("Work", &mut window);
    window
}

fn deliver_one_command(window: &mut WindowTester<'_>) {
    let folder = folder_of(window.focused_pane(), window);
    let commands = vec![package_command(&folder, "dev", "vite")];
    deliver(
        ReadProject::with(vec![package_source(&folder, commands)]),
        window,
    );
}

#[gpui::test]
fn tab_steps_through_the_filters_while_the_search_keeps_the_keyboard(cx: &mut TestAppContext) {
    let mut window = window_with_a_project(cx);
    open_palette(&mut window);
    deliver_one_command(&mut window);

    for filter in ["Project", "Panes", "Actions", "All"] {
        window.press("tab");
        assert_eq!(chosen_filter(&mut window), filter);
        assert!(window.has_keyboard_on(SEARCH));
    }
    for filter in FILTERS.into_iter().rev() {
        window.press("shift-tab");
        assert_eq!(chosen_filter(&mut window), filter);
    }

    window.click("palette-filter-panes");
    assert_eq!(names(&mut window), ["Notes"]);
    window.press("tab");
    assert_eq!(names(&mut window)[0], "Split right");
    window.press("shift-tab shift-tab");
    assert_eq!(names(&mut window), ["dev"]);
    assert!(window.has_keyboard_on(SEARCH));
}

#[gpui::test]
fn project_commands_opens_its_filter_then_closes_the_palette(cx: &mut TestAppContext) {
    let mut window = window_with_a_project(cx);
    let project_commands = ShortcutAction::ProjectCommands;

    open_project_filter(&mut window);
    assert_eq!(chosen_filter(&mut window), "Project");
    run(project_commands, &mut window);
    assert!(!window.is_on_screen(PALETTE));

    open_palette(&mut window);
    assert_eq!(chosen_filter(&mut window), "All");
    run(project_commands, &mut window);
    assert_eq!(chosen_filter(&mut window), "Project");
    window.press_shortcut(ShortcutAction::CommandPalette);
    assert!(!window.is_on_screen(PALETTE));
    assert!(window.has_keyboard_on("Terminal"));
}

#[gpui::test]
fn the_project_commands_row_shows_its_filter_with_an_empty_search(cx: &mut TestAppContext) {
    let mut window = window_with_a_project(cx);
    open_palette(&mut window);
    deliver_one_command(&mut window);

    search_and_choose("Project commands", &mut window);

    assert_eq!(chosen_filter(&mut window), "Project");
    assert_eq!(names(&mut window), ["dev"]);
    let reads = window.requests.all().into_iter().filter(|request| {
        matches!(
            request,
            Request::ProjectCommands(ProjectCommandsRequest::Read(_))
        )
    });
    assert_eq!(reads.count(), 1);
}

#[gpui::test]
fn on_a_server_only_the_project_filter_is_not_available(cx: &mut TestAppContext) {
    let mut window = window_with_a_project(cx);
    let pane = window.focused_pane();
    window.receive(server_event(pane, Some("staging")));
    open_palette(&mut window);
    let availability = ProjectCommandsAvailability::Unavailable(UnavailableReason::RemoteServer);
    let project = ReadProject {
        availability,
        has_draft: false,
    };
    deliver(project, &mut window);

    let shown = names(&mut window);
    assert_eq!(shown[..2], ["Notes", "Split right"]);
    window.press("tab");
    assert!(has_text("Not available in this pane", &mut window));
    window.press("tab");
    assert_eq!(names(&mut window), ["Notes"]);
}

#[gpui::test]
fn in_wsl_only_the_project_filter_is_not_available(cx: &mut TestAppContext) {
    let setup = SampleSetup {
        platform: Platform::Windows,
        ..SampleSetup::default()
    };
    let mut window = WindowTester::open(setup, cx);
    let shell = ShellId::Wsl("Ubuntu".into());
    window.change(|application, cx| application.open_tab(&shell, cx));
    open_palette(&mut window);
    deliver(
        ReadProject {
            availability: ProjectCommandsAvailability::Unavailable(UnavailableReason::Wsl),
            has_draft: false,
        },
        &mut window,
    );

    assert!(names(&mut window).contains(&"Split right".into()));
    window.press("tab");
    assert!(has_text("Not available in this pane", &mut window));
}

#[gpui::test]
fn panes_and_actions_show_before_the_project_is_read(cx: &mut TestAppContext) {
    let mut window = window_with_a_project(cx);
    open_palette(&mut window);

    assert_eq!(names(&mut window)[..2], ["Notes", "Split right"]);
    window.press("tab");
    assert!(has_text("Reading project commands…", &mut window));
}

#[gpui::test]
fn escape_clears_the_search_before_it_closes_and_arrows_wrap(cx: &mut TestAppContext) {
    for platform in [Platform::Mac, Platform::Windows] {
        let setup = SampleSetup {
            platform,
            ..SampleSetup::default()
        };
        let mut window = WindowTester::open(setup, cx);
        open_palette(&mut window);
        let all_rows = names(&mut window);

        window.press("up");
        let selected = selected_row(&mut window).unwrap();
        assert!(selected.starts_with(all_rows.last().unwrap()));
        window.press("down");
        let selected = selected_row(&mut window).unwrap();
        assert!(selected.starts_with(&all_rows[0]));

        window.type_instead("split");
        window.press("escape");
        assert_eq!(names(&mut window), all_rows);
        window.press("escape");
        assert!(!window.is_on_screen(PALETTE));
        assert!(window.has_keyboard_on("Terminal"));
    }
}

#[gpui::test]
fn the_filter_the_selection_and_the_count_are_announced(cx: &mut TestAppContext) {
    let mut window = window_with_a_project(cx);
    open_palette(&mut window);
    window.press("tab tab");

    let elements = window.accessible_elements();
    let announced = elements
        .iter()
        .find(|element| element.id().contains("command-palette-selection"));
    assert_eq!(announced.unwrap().label(), "Panes, Notes, zsh, ~, 1 of 1");
}

#[gpui::test]
fn new_tabs_are_in_the_filters_all_and_actions(cx: &mut TestAppContext) {
    let mut window = window_with_a_project(cx);
    open_palette(&mut window);
    deliver_one_command(&mut window);
    window.type_instead("new bash");

    let expected = ["New bash tab"];
    assert_eq!(names(&mut window), expected);
    for filter in ["Project", "Panes"] {
        window.press("tab");
        assert_eq!(chosen_filter(&mut window), filter);
        assert!(names(&mut window).is_empty(), "{filter}");
    }
    window.press("tab");
    assert_eq!(chosen_filter(&mut window), "Actions");
    assert_eq!(names(&mut window), expected);
}
