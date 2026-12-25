use image::RgbaImage;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::settings::{Settings, TabRows};
use omegaterm_engine::workspace::state::NARROWEST_TAB_BAR;

use crate::sample_events::branch_event;
use crate::sample_window::sample_window;
use crate::support::{Screen, assert_matches_accepted};

use super::support::{light_settings, repository_event, worktree_place};

const ROOMY_TAB_BAR: f64 = 340.0;
const LONG_NAME: &str = "feature/checkout-address-lookup-for-returning-guests";

struct Look {
    settings: Settings,
    tab_bar_width: f64,
}

fn one_line_settings() -> Settings {
    let mut settings = Settings::default();
    settings.look.tab_rows = TabRows::OneLine;
    settings
}

fn enters_worktree(pane: PaneId, name: &str) -> [Event; 2] {
    [
        branch_event(pane, name),
        repository_event(pane, worktree_place(name)),
    ]
}

fn events_of_worktrees(application: &Application) -> Vec<Event> {
    let tabs = &application.workspace().layout().tabs;
    let panes_of = |name: &str| {
        let tab = tabs.iter().find(|tab| tab.name == name).unwrap();
        tab.splits.pane_ids()
    };
    let first_tab = panes_of("Tab bar");
    [
        enters_worktree(first_tab[0], "command-alerts"),
        enters_worktree(first_tab[1], "command-alerts"),
        enters_worktree(first_tab[2], "quiet-otter"),
        enters_worktree(panes_of("Resize bug")[0], "resume-agents"),
        enters_worktree(panes_of("Checkout tests")[0], LONG_NAME),
        enters_worktree(panes_of("Notes")[0], "prompt-settings"),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn name_tabs_after_their_panes(application: &mut Application, cx: &mut gpui::Context<Application>) {
    for tab in application.workspace().layout().tabs.clone() {
        application.change_with(|workspace| workspace.with_renamed_tab(tab.id, ""), cx);
    }
}

fn window_with(look: Look) -> RgbaImage {
    let mut screen = Screen::new();
    let application = screen.update(|cx| sample_window(look.settings, cx));
    screen.update(|cx| {
        application.update(cx, |application, cx| {
            let events = events_of_worktrees(application);
            name_tabs_after_their_panes(application, cx);
            application.receive_all(events, cx);
            application.change_with(
                |workspace| workspace.with_tab_bar_width(look.tab_bar_width),
                cx,
            );
        });
    });
    screen.show_main_window(&application, |_| {})
}

#[test]
fn worktrees_are_marked_on_tabs_pane_rows_and_headers() {
    let screenshot = window_with(Look {
        settings: Settings::default(),
        tab_bar_width: ROOMY_TAB_BAR,
    });
    assert_matches_accepted("worktree_tabs", &screenshot);
}

#[test]
fn worktrees_are_marked_in_a_light_window() {
    let screenshot = window_with(Look {
        settings: light_settings(),
        tab_bar_width: ROOMY_TAB_BAR,
    });
    assert_matches_accepted("worktree_tabs_light", &screenshot);
}

#[test]
fn worktrees_are_marked_in_one_line_and_in_a_narrow_tab_bar() {
    let screenshot = window_with(Look {
        settings: one_line_settings(),
        tab_bar_width: NARROWEST_TAB_BAR,
    });
    assert_matches_accepted("worktree_tabs_in_one_line", &screenshot);
}
