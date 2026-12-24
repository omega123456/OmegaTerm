use gpui::{App, Context, Entity, Pixels, Size, px, size};
use image::RgbaImage;
use omegaterm_app::application::state::Application;
use omegaterm_app::main_window::window_content;
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::{
    Layout, Split, SplitDirection, SplitTree, Tab, TabBarMode, TabIcon,
};
use omegaterm_engine::contract::settings::{LookSettings, Settings, TabRows, ThemeName};
use omegaterm_engine::contract::shells::{Platform, ShellId};

use crate::sample_events::{
    agent_event, branch_event, codex, event_of_agent, project_event, running_event, server_event,
    shown_folder_event, waiting_event,
};
use crate::sample_window::{SampleApplication, group, pane_with, screen_event, tab, tab_in};
use crate::support::{Screen, assert_matches_accepted};

const WINDOW_SIZE: Size<Pixels> = size(px(1200.0), px(900.0));
const TAB_BAR_WIDTH: f64 = 300.0;
const THEMES: [(ThemeName, &str); 2] = [(ThemeName::TokyoNight, ""), (ThemeName::Paper, "_light")];

fn container(name: &str) -> ShellId {
    ShellId::Wsl(name.into())
}

fn windows_shells() -> Vec<ShellId> {
    vec![
        ShellId::PowerShell7,
        ShellId::PowerShell,
        ShellId::Cmd,
        ShellId::GitBash,
        container("shop-backend"),
        container("data-lab"),
        container("Ubuntu-24.04"),
    ]
}

fn beside(left: SplitTree, right: SplitTree) -> SplitTree {
    split(SplitDirection::SideBySide, left, right)
}

fn above(top: SplitTree, bottom: SplitTree) -> SplitTree {
    split(SplitDirection::Stacked, top, bottom)
}

fn split(direction: SplitDirection, first: SplitTree, second: SplitTree) -> SplitTree {
    SplitTree::Split(Box::new(Split::in_half(direction, first, second)))
}

fn six_mixed_panes() -> SplitTree {
    let on_this_computer = above(
        pane_with(ShellId::PowerShell7),
        above(
            pane_with(ShellId::PowerShell7),
            pane_with(ShellId::PowerShell7),
        ),
    );
    let elsewhere = above(
        pane_with(container("shop-backend")),
        above(
            pane_with(container("data-lab")),
            pane_with(ShellId::PowerShell7),
        ),
    );
    beside(on_this_computer, elsewhere)
}

fn layout() -> Layout {
    let shop = group("Shop", 0);
    let tools = group("Tools", 1);
    let in_shop = |name, icon, shell| tab_in(&shop, tab(name, icon, pane_with(shell)));
    let in_tools = |name, shell| tab_in(&tools, tab(name, None, pane_with(shell)));
    let mixed = Tab {
        lists_panes: true,
        ..tab_in(&shop, tab("shop", None, six_mixed_panes()))
    };
    let tabs = vec![
        mixed,
        in_shop("shop-api", None, container("shop-backend")),
        in_shop("reports", Some(TabIcon::Flask), container("data-lab")),
        in_shop("orders", Some(TabIcon::Database), container("shop-backend")),
        in_shop("billing", None, container("shop-backend")),
        in_shop("deploy", None, ShellId::PowerShell7),
        in_shop("web2", None, ShellId::PowerShell7),
        in_tools("build", ShellId::Cmd),
        in_tools("dotfiles", ShellId::GitBash),
        in_tools("scripts", ShellId::PowerShell),
        in_tools("sandbox", container("Ubuntu-24.04")),
    ];
    Layout {
        active_tab: tabs.first().map(|tab| tab.id),
        groups: vec![shop, tools],
        tabs,
        ..Layout::default()
    }
}

fn panes_of(name: &str, application: &Application) -> Vec<PaneId> {
    let tabs = &application.workspace().layout().tabs;
    let tab = tabs.iter().find(|tab| tab.name == name).unwrap();
    tab.splits.pane_ids()
}

fn events(application: &Application) -> Vec<Event> {
    let mixed = panes_of("shop", application);
    let pane_of = |name| panes_of(name, application)[0];
    let everywhere = application
        .workspace()
        .all_panes()
        .into_iter()
        .flat_map(|pane| {
            [
                shown_folder_event(pane, Some("~/shop")),
                project_event(pane, "shop"),
                branch_event(pane, "main"),
                waiting_event(pane),
                screen_event(pane),
            ]
        });
    everywhere
        .chain([
            running_event(mixed[0], "cargo build --release"),
            agent_event(mixed[1], AgentStatus::Working),
            event_of_agent(codex(), mixed[2], AgentStatus::Done),
            agent_event(mixed[3], AgentStatus::NeedsYou),
            server_event(mixed[5], Some("web1")),
            running_event(pane_of("reports"), "make test"),
            agent_event(pane_of("orders"), AgentStatus::Working),
            agent_event(pane_of("billing"), AgentStatus::NeedsYou),
            server_event(pane_of("deploy"), Some("web1")),
            agent_event(pane_of("deploy"), AgentStatus::Done),
            server_event(pane_of("web2"), Some("web2")),
            running_event(pane_of("scripts"), "./release.ps1"),
            running_event(pane_of("sandbox"), "make"),
        ])
        .collect()
}

fn open(settings: Settings, cx: &mut App) -> Entity<Application> {
    let application = SampleApplication {
        platform: Platform::Windows,
        shells: windows_shells(),
        settings,
        layout: layout(),
    }
    .open(cx);
    application.update(cx, |application, cx| {
        application.receive_all(events(application), cx);
    });
    application
}

#[derive(Clone, Copy)]
struct Scene {
    name: &'static str,
    tab_rows: TabRows,
    mode: TabBarMode,
    shown_tab: &'static str,
}

const TWO_LINES: Scene = Scene {
    name: "shell_marks",
    tab_rows: TabRows::TwoLines,
    mode: TabBarMode::Open,
    shown_tab: "shop",
};

impl Scene {
    fn assert_matches(self) {
        for (theme, ending) in THEMES {
            let screenshot = self.screenshot_in(theme);
            assert_matches_accepted(&format!("{}{ending}", self.name), &screenshot);
        }
    }

    fn screenshot_in(self, theme: ThemeName) -> RgbaImage {
        let look = LookSettings {
            theme,
            tab_rows: self.tab_rows,
            ..LookSettings::default()
        };
        let settings = Settings {
            look,
            ..Settings::default()
        };
        let mut screen = Screen::new();
        let application = screen.update(|cx| open(settings, cx));
        screen.update(|cx| application.update(cx, |application, cx| self.show(application, cx)));
        screen.show(WINDOW_SIZE, |window, cx| {
            window_content(&application, window, cx)
        })
    }

    fn show(self, application: &mut Application, cx: &mut Context<Application>) {
        let pane = *panes_of(self.shown_tab, application).last().unwrap();
        application.focus_pane(pane, cx);
        application.change_with(
            |workspace| {
                workspace
                    .with_tab_bar_width(TAB_BAR_WIDTH)
                    .with_tab_bar_mode(self.mode)
            },
            cx,
        );
    }
}

#[test]
fn every_shell_and_place_has_its_own_mark_in_rows_of_two_lines() {
    TWO_LINES.assert_matches();
}

#[test]
fn every_shell_and_place_has_its_own_mark_in_rows_of_one_line() {
    Scene {
        name: "shell_marks_one_line",
        tab_rows: TabRows::OneLine,
        ..TWO_LINES
    }
    .assert_matches();
}

#[test]
fn every_shell_and_place_has_its_own_mark_in_a_tab_bar_of_icons() {
    Scene {
        name: "shell_marks_icons",
        mode: TabBarMode::Icons,
        ..TWO_LINES
    }
    .assert_matches();
}

#[test]
fn every_shell_and_place_has_its_own_mark_in_a_low_tab_bar_of_icons() {
    Scene {
        name: "shell_marks_icons_one_line",
        tab_rows: TabRows::OneLine,
        mode: TabBarMode::Icons,
        ..TWO_LINES
    }
    .assert_matches();
}

#[test]
fn the_title_of_the_window_says_where_a_single_pane_runs() {
    Scene {
        name: "shell_marks_window_title",
        shown_tab: "billing",
        ..TWO_LINES
    }
    .assert_matches();
}
