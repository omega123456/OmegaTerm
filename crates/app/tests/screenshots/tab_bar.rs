use gpui::{App, Bounds, Entity, Pixels, Point, point, px, size};
use omegaterm_app::application::events::{ApplicationEvent, RenamedItem};
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::problems::SettingsProblem;
use omegaterm_engine::contract::settings::{LookSettings, Settings, TabRows};

use crate::sample_events::branch_event;
use crate::sample_worktrees::{repository_event, worktree_place};
use crate::scene::Scene;
use crate::support::{point_at, press_in_window};

const TAB_BAR: Bounds<Pixels> = Bounds {
    origin: point(px(0.0), px(40.0)),
    size: size(px(250.0), px(620.0)),
};
const ROOMY_TAB_BAR_WIDTH: f64 = 340.0;
const ROOMY_TAB_BAR: Bounds<Pixels> = Bounds {
    origin: point(px(0.0), px(40.0)),
    size: size(px(342.0), px(620.0)),
};
const ON_THE_TAB_WITH_THREE_PANES: Point<Pixels> = point(px(100.0), px(172.0));
const LONG_NAME: &str = "feature/checkout-address-lookup-for-returning-guests";

#[test]
fn one_line_rows_a_settings_problem_and_renaming_look_as_accepted() {
    let look = LookSettings {
        tab_rows: TabRows::OneLine,
        ..LookSettings::default()
    };
    let settings = Settings {
        look,
        ..Settings::default()
    };
    let scene = Scene {
        settings,
        ..Scene::of("tab_bar_one_line", TAB_BAR)
    };
    scene.assert_matches_in_both_themes(|application, cx| {
        application.update(cx, |application, cx| {
            let problem = SettingsProblem {
                line: Some(3),
                message: "There is no setting called \"fontsize\". Did you mean \"font_size\"?"
                    .into(),
            };
            application.receive(Event::SettingsProblemsChanged(vec![problem]), cx);
            let tab = application.workspace().active_tab().unwrap().id;
            cx.emit(ApplicationEvent::RenamingWanted(RenamedItem::Tab(tab)));
        });
    });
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

fn show_tabs_in_worktrees(application: &Entity<Application>, cx: &mut App) {
    application.update(cx, |application, cx| {
        let events = events_of_worktrees(application);
        for tab in application.workspace().layout().tabs.clone() {
            application.change_with(|workspace| workspace.with_renamed_tab(tab.id, ""), cx);
        }
        application.receive_all(events, cx);
        application.change_with(
            |workspace| workspace.with_tab_bar_width(ROOMY_TAB_BAR_WIDTH),
            cx,
        );
    });
}

#[test]
fn worktrees_the_keyboard_and_the_pointer_are_marked_on_the_rows() {
    let scene = Scene::of("tab_bar_worktrees", ROOMY_TAB_BAR);
    scene.assert_matches_in_both_themes(|application, cx| {
        show_tabs_in_worktrees(application, cx);
        press_in_window("cmd-f6 up", cx);
        point_at(ON_THE_TAB_WITH_THREE_PANES, cx);
    });
}
