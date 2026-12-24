use std::time::Duration;

use gpui::{Context, Pixels, Point, point, px};
use omegaterm_app::actions::run_shortcut;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::Tab;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::settings::{LookSettings, Settings, TabRows, ThemeName};
use omegaterm_engine::contract::shells::{CommandLineKind, ShellId};
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::workspace::state::NARROWEST_TAB_BAR;

use crate::sample_events::{
    branch_event, command_line_event, events_in_a_project_on, project_event, running_event,
    server_event, shown_folder_event, waiting_event,
};
use crate::sample_window::sample_window;
use crate::support::{Screen, assert_matches_accepted, point_at};

const LONG_SERVER: &str = "build-machine-7.internal.example.com";
const ROOMY_TAB_BAR: f64 = 340.0;
const NAME_OF_THE_FIRST_TAB: Point<Pixels> = point(px(80.0), px(164.0));
const LONGER_THAN_A_TOOLTIP_WAITS: Duration = Duration::from_secs(2);
const THEMES: [ShownTheme; 2] = [
    ShownTheme {
        theme: ThemeName::TokyoNight,
        ending: "",
    },
    ShownTheme {
        theme: ThemeName::Paper,
        ending: "_light",
    },
];

#[derive(Clone, Copy)]
struct ShownTheme {
    theme: ThemeName,
    ending: &'static str,
}

#[derive(Clone, Copy)]
struct Scene {
    name: &'static str,
    tab_rows: TabRows,
    tab_bar_width: f64,
    pointer: Option<Point<Pixels>>,
    prepare: fn(&mut Application, &mut Context<Application>),
    after_opening: fn(&mut Application, &mut Context<Application>),
}

const SERVERS: Scene = Scene {
    name: "servers",
    tab_rows: TabRows::TwoLines,
    tab_bar_width: ROOMY_TAB_BAR,
    pointer: None,
    prepare: show_two_servers,
    after_opening: |_, _| {},
};

fn assert_scene_matches(scene: Scene) {
    for shown in THEMES {
        let look = LookSettings {
            theme: shown.theme,
            tab_rows: scene.tab_rows,
            ..LookSettings::default()
        };
        let settings = Settings {
            look,
            ..Settings::default()
        };
        assert_scene_matches_with(scene, settings, shown.ending);
    }
}

fn assert_scene_matches_with(scene: Scene, settings: Settings, ending: &str) {
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(settings, cx));
    screen.update(|cx| {
        application.update(cx, |application, cx| {
            application.change_with(
                |workspace| workspace.with_tab_bar_width(scene.tab_bar_width),
                cx,
            );
            (scene.prepare)(application, cx);
        });
    });
    if scene.pointer.is_some() {
        screen.wait_before_picture(LONGER_THAN_A_TOOLTIP_WAITS);
    }

    let screenshot = screen.show_main_window(&application, |cx| {
        application.update(cx, scene.after_opening);
        if let Some(pointer) = scene.pointer {
            point_at(pointer, cx);
        }
    });

    assert_matches_accepted(&format!("{}{ending}", scene.name), &screenshot);
}

fn show_two_servers(application: &mut Application, cx: &mut Context<Application>) {
    show_panes_on("web1", application, cx);
}

fn show_panes_on(server: &str, application: &mut Application, cx: &mut Context<Application>) {
    let first_tab = application.workspace().active_tab().unwrap().clone();
    let notes = tab_named("Notes", application);
    let panes = first_tab.splits.pane_ids();
    application.change_with(
        |workspace| {
            workspace
                .with_renamed_tab(first_tab.id, "")
                .with_tab_icon(first_tab.id, None)
                .with_renamed_tab(notes.id, "")
                .with_tab_icon(notes.id, None)
        },
        cx,
    );
    let without_agent = Event::Pane {
        pane: panes[0],
        event: PaneEvent::AgentChanged(None),
    };
    let events = [without_agent]
        .into_iter()
        .chain(events_in_a_project_on(server, panes[0]))
        .chain([running_event(panes[0], "make"), waiting_event(panes[1])])
        .chain(events_in_a_project_on("db1", panes[1]))
        .chain(events_in_the_home_folder_of("staging", notes.focused_pane));
    application.receive_all(events.collect(), cx);
    application.focus_pane(panes[0], cx);
}

fn tab_named(name: &str, application: &Application) -> Tab {
    let tabs = &application.workspace().layout().tabs;
    tabs.iter().find(|tab| tab.name == name).unwrap().clone()
}

fn events_in_the_home_folder_of(server: &str, pane: PaneId) -> [Event; 4] {
    let without_branch = Event::Pane {
        pane,
        event: PaneEvent::BranchChanged(None),
    };
    [
        without_branch,
        server_event(pane, Some(server)),
        shown_folder_event(pane, Some("~")),
        project_event(pane, "~"),
    ]
}

#[test]
fn servers_are_named_on_the_tabs_the_pane_rows_and_the_headers() {
    assert_scene_matches(SERVERS);
}

#[test]
fn servers_are_named_in_rows_of_one_line() {
    assert_scene_matches(Scene {
        name: "servers_one_line",
        tab_rows: TabRows::OneLine,
        ..SERVERS
    });
}

#[test]
fn a_tab_bar_of_icons_marks_the_tabs_on_a_server() {
    assert_scene_matches(Scene {
        name: "servers_icons",
        after_opening: Application::switch_tab_bar,
        ..SERVERS
    });
}

#[test]
fn a_long_server_name_is_cut_at_its_end_and_told_whole_to_the_pointer() {
    assert_scene_matches(Scene {
        name: "servers_long",
        tab_bar_width: NARROWEST_TAB_BAR,
        pointer: Some(NAME_OF_THE_FIRST_TAB),
        prepare: |application, cx| show_panes_on(LONG_SERVER, application, cx),
        ..SERVERS
    });
}

#[test]
fn linux_panes_show_their_project_and_whether_they_have_a_command_line() {
    assert_scene_matches(Scene {
        name: "linux_panes",
        prepare: |application, cx| application.open_tab(&ShellId::Wsl("Ubuntu".into()), cx),
        after_opening: show_two_linux_panes,
        ..SERVERS
    });
}

fn show_two_linux_panes(application: &mut Application, cx: &mut Context<Application>) {
    let with_command_line = application.workspace().focused_pane().unwrap().id;
    run_shortcut(application, ShortcutAction::SplitRight, cx);
    let plain = application.workspace().focused_pane().unwrap().id;
    application.receive_all(
        vec![
            command_line_event(with_command_line, CommandLineKind::HiddenFish),
            shown_folder_event(with_command_line, Some("~/api")),
            project_event(with_command_line, "api"),
            branch_event(with_command_line, "main"),
            waiting_event(with_command_line),
            command_line_event(plain, CommandLineKind::Plain),
            waiting_event(plain),
        ],
        cx,
    );
    application.focus_pane(with_command_line, cx);
}

#[test]
fn the_switched_off_command_line_over_ssh_can_be_brought_back() {
    for shown in THEMES {
        let mut settings = Settings::default();
        settings.look.theme = shown.theme;
        settings.general.ssh_command_line = false;
        let scene = Scene {
            name: "settings_ssh_off",
            prepare: |_, _| {},
            after_opening: |application, cx| application.open_settings(SettingsPage::General, cx),
            ..SERVERS
        };
        assert_scene_matches_with(scene, settings, shown.ending);
    }
}
