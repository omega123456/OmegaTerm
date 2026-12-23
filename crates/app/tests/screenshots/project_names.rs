use image::RgbaImage;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::settings::{LookSettings, Settings};
use omegaterm_engine::workspace::state::NARROWEST_TAB_BAR;

use crate::sample_events::{branch_event, project_event};
use crate::sample_window::sample_window;
use crate::support::{Screen, assert_matches_accepted};

const ROOMY_TAB_BAR: f64 = 340.0;
const LONG_PROJECT: &str = "a-project-with-a-rather-long-name";
const LONG_BRANCH: &str = "feature/a-branch-with-a-rather-long-name";

#[derive(Clone, Copy)]
struct ShownProjects {
    app_zoom: u16,
    tab_bar_width: f64,
    first_project: &'static str,
    first_branch: &'static str,
}

fn window_with(shown: ShownProjects) -> RgbaImage {
    let settings = Settings {
        look: LookSettings {
            app_zoom: shown.app_zoom,
            ..LookSettings::default()
        },
        ..Settings::default()
    };
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(settings, cx));
    screen.update(|cx| {
        application.update(cx, |application, cx| {
            name_the_first_tab_after_its_project(application, cx);
            show_projects(application, shown, cx);
        });
    });
    screen.show_main_window(&application, |_| {})
}

fn name_the_first_tab_after_its_project(
    application: &mut Application,
    cx: &mut gpui::Context<Application>,
) {
    let tab = application.workspace().active_tab().unwrap().id;
    let first_pane = application.workspace().visible_panes()[0];
    application.change_with(|workspace| workspace.with_renamed_tab(tab, ""), cx);
    application.focus_pane(first_pane, cx);
}

fn show_projects(
    application: &mut Application,
    shown: ShownProjects,
    cx: &mut gpui::Context<Application>,
) {
    let panes = application.workspace().visible_panes();
    let events = [
        project_event(panes[0], shown.first_project),
        branch_event(panes[0], shown.first_branch),
        project_event(panes[2], "AxoPane"),
        branch_event(panes[2], "develop"),
    ];
    application.receive_all(events.into(), cx);
    application.change_with(
        |workspace| workspace.with_tab_bar_width(shown.tab_bar_width),
        cx,
    );
}

#[test]
fn projects_are_named_on_the_tab_the_pane_rows_and_the_headers() {
    let screenshot = window_with(ShownProjects {
        app_zoom: 100,
        tab_bar_width: ROOMY_TAB_BAR,
        first_project: "omegaTerm",
        first_branch: "main",
    });

    assert_matches_accepted("project_names", &screenshot);
}

#[test]
fn long_projects_and_branches_are_shortened() {
    let screenshot = window_with(ShownProjects {
        app_zoom: 100,
        tab_bar_width: ROOMY_TAB_BAR,
        first_project: LONG_PROJECT,
        first_branch: LONG_BRANCH,
    });

    assert_matches_accepted("project_names_long", &screenshot);
}

#[test]
fn projects_give_way_in_a_narrow_tab_bar_at_150_percent() {
    let screenshot = window_with(ShownProjects {
        app_zoom: 150,
        tab_bar_width: NARROWEST_TAB_BAR,
        first_project: "omegaTerm",
        first_branch: "main",
    });

    assert_matches_accepted("project_names_narrow", &screenshot);
}
