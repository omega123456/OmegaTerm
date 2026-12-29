use std::sync::Arc;

use gpui::{Pixels, TestAppContext, px};
use omegaterm_app::application::state::Application;
use omegaterm_app::tab_bar::rows::{TabBarRows, TabRow};
use omegaterm_app::window::picture::{Picture, PictureKind};
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::{TabBarMode, TabIcon};
use omegaterm_engine::contract::settings::{LookSettings, Settings, TabRows};
use omegaterm_engine::contract::shells::{CommandLineKind, Platform, ShellId};
use omegaterm_engine::workspace::state::{NARROWEST_TAB_BAR, WIDEST_TAB_BAR};

use crate::support::events_elsewhere::{command_line_event, events_in_a_project_on};
use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{
    agent_event, branch_event, project_event, running_event, server_event, shown_folder_event,
    waiting_event,
};
use crate::support::window_tester::WindowTester;

const LONG_SERVER: &str = "build-machine-7.a-region-far-away.internal.example.com";
const HALF_A_PIXEL: Pixels = px(0.5);

fn receive_all(window: &mut WindowTester<'_>, events: impl IntoIterator<Item = Event>) {
    for event in events {
        window.receive(event);
    }
}

fn window_on<'test>(server: &str, cx: &'test mut TestAppContext) -> WindowTester<'test> {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.cx.update(|_, cx| cx.set_reduce_motion(true));
    let pane = window.focused_pane();
    receive_all(&mut window, events_in_a_project_on(server, pane));
    window
}

const fn server_picture() -> Picture {
    Picture {
        kind: PictureKind::Icon(TabIcon::Server),
        band: None,
    }
}

fn leave_the_server(window: &mut WindowTester<'_>, pane: PaneId) {
    let events = [
        server_event(pane, None),
        shown_folder_event(pane, None),
        project_event(pane, "omegaTerm"),
        branch_event(pane, "develop"),
    ];
    receive_all(window, events);
}

fn rows_found_by(filter: &str, window: &WindowTester<'_>) -> Vec<TabRow> {
    let rows = window.application.read_with(window.cx, |application, _| {
        TabBarRows::new(application, filter)
    });
    rows.loose_tabs
}

fn only_row(window: &WindowTester<'_>) -> TabRow {
    rows_found_by("", window)[0].clone()
}

fn use_look(window: &mut WindowTester<'_>, look: LookSettings) {
    let settings = Settings {
        look,
        ..Settings::default()
    };
    window.receive(Event::SettingsChanged(Arc::new(settings)));
}

fn use_tab_bar_width(window: &mut WindowTester<'_>, width: f64) {
    window.change(|application, cx| {
        application.change_with(|workspace| workspace.with_tab_bar_width(width), cx);
    });
}

#[gpui::test]
fn a_waiting_tab_names_its_server_project_and_folder_there(cx: &mut TestAppContext) {
    let window = window_on("web1", cx);

    let row = only_row(&window);

    assert_eq!(row.name, "web1 · api");
    assert_eq!(row.subtitle, "~/api · main");
    assert_eq!(row.picture, server_picture());
    assert_eq!(row.accessible_name(), "web1 · api, Idle");
}

#[gpui::test]
fn a_running_command_is_named_with_its_server(cx: &mut TestAppContext) {
    let mut window = window_on("web1", cx);
    let pane = window.focused_pane();

    window.receive(running_event(pane, "make"));

    let row = only_row(&window);
    assert_eq!(row.name, "web1 · api");
    assert_eq!(row.subtitle, "web1: make · 1m 47s");
    assert_eq!(row.accessible_name(), "web1 · api, Working");
}

#[gpui::test]
fn in_the_home_folder_of_a_server_only_the_server_is_named(cx: &mut TestAppContext) {
    let mut window = window_on("web1", cx);
    let pane = window.focused_pane();

    window.receive(project_event(pane, "~"));

    assert_eq!(window.tab_names(), ["web1"]);
}

#[gpui::test]
fn a_login_that_is_not_finished_looks_like_any_command(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();

    window.receive(running_event(pane, "ssh web1"));

    let row = only_row(&window);
    assert_eq!(row.name, "~");
    assert_eq!(row.subtitle, "ssh web1 · 1m 47s");
    assert_eq!(row.picture, Picture::of_shell(&ShellId::Zsh));
}

#[gpui::test]
fn among_several_panes_the_title_on_a_server_appears_once(cx: &mut TestAppContext) {
    let mut window = window_on("web1", cx);
    let pane_on_server = window.focused_pane();
    window.split_to_the_right();
    assert_eq!(only_row(&window).subtitle, "2 panes");

    window.receive(running_event(pane_on_server, "make"));

    assert_eq!(only_row(&window).subtitle, "web1: make · 1m 47s");
}

#[gpui::test]
fn a_tab_with_two_servers_and_this_computer_follows_the_focused_pane(cx: &mut TestAppContext) {
    let mut window = window_on("web1", cx);
    window.split_to_the_right();
    let on_second_server = window.focused_pane();
    receive_all(
        &mut window,
        events_in_a_project_on("db.example.com", on_second_server),
    );
    window.split_to_the_right();
    let on_this_computer = window.focused_pane();
    leave_the_server(&mut window, on_this_computer);

    let panes = window.shown_tab().splits.pane_ids();
    let expected = [
        ("web1 · api", server_picture()),
        ("db.example.com · api", server_picture()),
        ("omegaTerm", Picture::of_shell(&ShellId::Zsh)),
    ];
    for (pane, (name, picture)) in panes.into_iter().zip(expected) {
        window.change(|application, cx| application.focus_pane(pane, cx));
        let row = only_row(&window);
        assert_eq!(row.name, name);
        assert_eq!(row.picture, picture);
    }
    for text in ["web1", "DB.example"] {
        assert_eq!(rows_found_by(text, &window).len(), 1, "{text}");
    }
    assert!(rows_found_by("web2", &window).is_empty());
}

#[gpui::test]
fn after_a_server_everything_shows_this_computer_again(cx: &mut TestAppContext) {
    let mut window = window_on("web1", cx);
    let pane = window.focused_pane();

    leave_the_server(&mut window, pane);

    let row = only_row(&window);
    assert_eq!(row.name, "omegaTerm");
    assert_eq!(row.subtitle, "~ · develop");
    assert_eq!(row.picture, Picture::of_shell(&ShellId::Zsh));
    assert!(rows_found_by("web1", &window).is_empty());
}

#[gpui::test]
fn a_typed_name_and_a_chosen_icon_stay_on_a_server(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let tab = window.shown_tab().id;
    let pane = window.focused_pane();
    window.change(|application, cx| {
        application.change_with(
            |workspace| {
                workspace
                    .with_renamed_tab(tab, "Deployment")
                    .with_tab_icon(tab, Some(TabIcon::Globe))
            },
            cx,
        );
    });

    receive_all(&mut window, events_in_a_project_on("web1", pane));
    let on_server = only_row(&window);
    leave_the_server(&mut window, pane);
    let back = only_row(&window);

    for (row, band) in [(on_server, Some("SSH")), (back, None)] {
        assert_eq!(row.name, "Deployment");
        assert_eq!(row.picture.kind, PictureKind::Icon(TabIcon::Globe));
        assert_eq!(row.picture.band, band);
    }
}

#[gpui::test]
fn the_picture_of_an_agent_stays_beside_a_pane_on_a_server(cx: &mut TestAppContext) {
    let mut window = window_on("web1", cx);
    let pane_on_server = window.focused_pane();
    window.split_to_the_right();
    let agent_pane = window.focused_pane();
    window.receive(agent_event(agent_pane, AgentStatus::Working));

    window.change(|application, cx| application.focus_pane(pane_on_server, cx));

    let row = only_row(&window);
    assert_eq!(row.name, "web1 · api");
    assert!(matches!(row.picture.kind, PictureKind::Agent(_)));
}

#[gpui::test]
fn a_linux_tab_keeps_its_project_as_its_name(cx: &mut TestAppContext) {
    let setup = SampleSetup {
        platform: Platform::Windows,
        ..SampleSetup::default()
    };
    let mut window = WindowTester::open(setup, cx);
    let shell = ShellId::Wsl("Ubuntu".into());
    window.change(|application, cx| application.open_tab(&shell, cx));
    let pane = window.focused_pane();

    let events = [
        command_line_event(pane, CommandLineKind::HiddenFish),
        shown_folder_event(pane, Some("~/api")),
        project_event(pane, "api"),
        branch_event(pane, "main"),
        waiting_event(pane),
    ];
    receive_all(&mut window, events);

    let row = rows_found_by("", &window)[1].clone();
    assert_eq!(row.name, "api");
    assert_eq!(row.subtitle, "~/api · main");
    assert_eq!(row.picture, Picture::of_shell(&shell));
    window.receive(running_event(pane, "make"));
    let row = rows_found_by("", &window)[1].clone();
    assert_eq!(row.subtitle, "make · 1m 47s");
}

#[gpui::test]
fn the_rows_of_the_panes_say_which_server_they_are_on(cx: &mut TestAppContext) {
    let mut window = window_on("web1", cx);
    let pane_on_server = window.focused_pane();
    window.split_to_the_right();
    let tab = window.shown_tab().id;
    window.click(&format!("unfold-{tab}"));

    for pane in window.shown_tab().splits.pane_ids() {
        assert!(window.is_on_screen(&format!("row-picture-{pane}")));
    }
    for name in ["Server web1, api, Idle", "zsh, ~, Idle"] {
        assert!(window.accessible("Button", name).is_some(), "{name}");
    }

    window.receive(running_event(pane_on_server, "make"));
    let name = "Server web1: make, api, Working";
    assert!(window.accessible("Button", name).is_some());
}

#[gpui::test]
fn a_tab_bar_of_icons_still_says_the_server(cx: &mut TestAppContext) {
    let mut window = window_on("web1", cx);

    window.change(Application::switch_tab_bar);

    let name = "web1 · api, Idle";
    assert!(window.accessible("Tab", name).is_some());
}

#[gpui::test]
fn a_cut_name_is_told_whole_and_never_covers_anything(cx: &mut TestAppContext) {
    let mut window = window_on(LONG_SERVER, cx);
    let pane = window.focused_pane();
    window.receive(running_event(pane, "make"));
    window.split_to_the_right();
    let tab = window.shown_tab().id;
    window.change(|application, cx| {
        application.change_with(
            |workspace| {
                workspace
                    .with_panes_listed(tab, true)
                    .with_tab_bar_mode(TabBarMode::Open)
            },
            cx,
        );
        application.focus_pane(pane, cx);
    });
    let looks = LookSettings::APP_ZOOM_STEPS
        .into_iter()
        .flat_map(|app_zoom| {
            [TabRows::OneLine, TabRows::TwoLines].map(|tab_rows| LookSettings {
                app_zoom,
                tab_rows,
                ..LookSettings::default()
            })
        });

    for look in looks {
        use_look(&mut window, look);
        for width in [NARROWEST_TAB_BAR, WIDEST_TAB_BAR] {
            use_tab_bar_width(&mut window, width);
            assert_name_stays_inside_its_row(&mut window);
            assert_time_stays_beside_the_title(&mut window, pane);
        }
        use_tab_bar_width(&mut window, NARROWEST_TAB_BAR);
        let whole_name = format!("whole name: {LONG_SERVER} · api");
        assert!(window.is_on_screen(&whole_name));
    }
}

fn assert_name_stays_inside_its_row(window: &mut WindowTester<'_>) {
    let tab = window.shown_tab().id;
    let row = window.place_of(&format!("tab-{tab}"));
    let name = window.place_of(&format!("tab-name-{tab}"));
    assert!(name.left() >= row.left());
    assert!(name.right() <= row.right() + HALF_A_PIXEL);
    assert!(name.top() >= row.top() - HALF_A_PIXEL);
    assert!(name.bottom() <= row.bottom() + HALF_A_PIXEL);
}

fn assert_time_stays_beside_the_title(window: &mut WindowTester<'_>, pane: PaneId) {
    let row = window.place_of(&format!("pane-row-{pane}"));
    let title = window.place_of(&format!("row-title-{pane}"));
    let time = window.place_of(&format!("row-time-{pane}"));
    assert!(title.right() <= time.left());
    assert!(time.right() <= row.right());
}

#[gpui::test]
fn a_name_with_enough_room_has_no_tooltip(cx: &mut TestAppContext) {
    let mut window = window_on("web1", cx);

    assert!(!window.is_on_screen("whole name: web1 · api"));
}
