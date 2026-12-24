use std::sync::Arc;

use gpui::{Pixels, TestAppContext, px};
use omegaterm_app::application::state::Application;
use omegaterm_app::tab_bar::rows::TabBarRows;
use omegaterm_app::window::picture::{Picture, PictureKind};
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::layout::TabIcon;
use omegaterm_engine::contract::shells::{Platform, ShellId};

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{agent_event, claude, project_event, server_event};
use crate::support::window_tester::WindowTester;

const CONTAINER: &str = "shop-backend";
const MARK_WIDTH: Pixels = px(28.0);

fn window_in<'test>(shell: &ShellId, cx: &'test mut TestAppContext) -> WindowTester<'test> {
    let setup = SampleSetup {
        platform: Platform::Windows,
        linux_systems: vec![CONTAINER.into()],
        ..SampleSetup::default()
    };
    let mut window = WindowTester::open(setup, cx);
    window.change(|application, cx| application.open_tab(shell, cx));
    window
}

fn container() -> ShellId {
    ShellId::Wsl(CONTAINER.into())
}

fn picture_of_shown_tab(window: &WindowTester<'_>) -> Picture {
    let shown = window.shown_tab().id;
    let rows = window
        .application
        .read_with(window.cx, |application, _| TabBarRows::new(application, ""));
    let mut tabs = rows.loose_tabs.into_iter();
    tabs.find(|tab| tab.id == shown).unwrap().picture
}

fn choose_icon(icon: TabIcon, window: &mut WindowTester<'_>) {
    let tab = window.shown_tab().id;
    window.change(|application, cx| {
        application.change_with(|workspace| workspace.with_tab_icon(tab, Some(icon)), cx);
    });
}

fn picture(kind: PictureKind, band: Option<&'static str>) -> Picture {
    Picture { kind, band }
}

fn assert_picture_in_every_place(
    prepare: fn(&mut WindowTester<'_>),
    kind: &PictureKind,
    cx: &mut TestAppContext,
) {
    for (shell, band) in [(ShellId::PowerShell, None), (container(), Some("WSL"))] {
        let mut window = window_in(&shell, cx);
        let pane = window.focused_pane();
        prepare(&mut window);
        assert_eq!(
            picture_of_shown_tab(&window),
            picture(kind.clone(), band),
            "{shell}"
        );

        window.receive(server_event(pane, Some("web1")));
        assert_eq!(
            picture_of_shown_tab(&window),
            picture(kind.clone(), Some("SSH")),
            "{shell}"
        );
    }
}

#[gpui::test]
fn an_own_icon_says_where_the_focused_pane_runs(cx: &mut TestAppContext) {
    let kind = PictureKind::Icon(TabIcon::Flask);
    assert_picture_in_every_place(|window| choose_icon(TabIcon::Flask, window), &kind, cx);
}

#[gpui::test]
fn the_logo_of_an_agent_says_where_it_runs(cx: &mut TestAppContext) {
    let start_agent = |window: &mut WindowTester<'_>| {
        let pane = window.focused_pane();
        window.receive(agent_event(pane, AgentStatus::Working));
    };
    let kind = PictureKind::Agent(Arc::new(claude()));
    assert_picture_in_every_place(start_agent, &kind, cx);
}

#[gpui::test]
fn a_shell_shows_its_letters_and_a_server_its_icon(cx: &mut TestAppContext) {
    for (shell, band) in [(ShellId::Cmd, None), (container(), Some("WSL"))] {
        let mut window = window_in(&shell, cx);
        let pane = window.focused_pane();
        let of_shell = picture(PictureKind::Shell(shell), band);
        assert_eq!(picture_of_shown_tab(&window), of_shell);

        window.receive(server_event(pane, Some("web1")));
        let of_server = picture(PictureKind::Icon(TabIcon::Server), None);
        assert_eq!(picture_of_shown_tab(&window), of_server);

        window.receive(server_event(pane, None));
        assert_eq!(picture_of_shown_tab(&window), of_shell);
    }
}

#[gpui::test]
fn the_pane_of_the_agent_decides_about_the_band_of_its_logo(cx: &mut TestAppContext) {
    let mut window = window_in(&container(), cx);
    let with_agent = window.focused_pane();
    window.receive(agent_event(with_agent, AgentStatus::Working));
    window.split_to_the_right();
    let focused = window.focused_pane();

    window.receive(server_event(focused, Some("web1")));

    assert_eq!(picture_of_shown_tab(&window).band, Some("WSL"));
}

#[gpui::test]
fn the_title_of_the_window_says_where_its_only_pane_runs(cx: &mut TestAppContext) {
    let mut window = window_in(&container(), cx);
    let pane = window.focused_pane();
    assert!(window.is_on_screen("title-picture"));
    assert!(!window.is_on_screen("title-place"));

    window.receive(project_event(pane, "shop-api"));
    assert!(window.is_on_screen("title-place"));
    assert_eq!(window.place_of("title-picture").size.width, MARK_WIDTH);

    window.split_to_the_right();
    assert!(!window.is_on_screen("title-picture"));
    assert!(!window.is_on_screen("title-place"));
}

#[gpui::test]
fn the_title_of_the_window_names_a_server_once(cx: &mut TestAppContext) {
    let mut window = window_in(&ShellId::Cmd, cx);
    let pane = window.focused_pane();
    assert!(!window.is_on_screen("title-picture"));

    window.receive(server_event(pane, Some("web1")));

    assert!(window.is_on_screen("title-picture"));
    assert!(!window.is_on_screen("title-place"));
}

#[gpui::test]
fn a_tab_bar_of_icons_still_says_the_linux_system(cx: &mut TestAppContext) {
    let mut window = window_in(&container(), cx);
    let pane = window.focused_pane();
    window.receive(project_event(pane, "shop-api"));

    window.change(Application::switch_tab_bar);

    let name = "shop-api, shop-backend (WSL), Idle";
    assert!(window.accessible("Tab", name).is_some());
    let without_project = Event::Pane {
        pane,
        event: PaneEvent::ProjectChanged(None),
    };
    window.receive(without_project);
    let name = "shop-backend (WSL), Idle";
    assert!(window.accessible("Tab", name).is_some());
}
