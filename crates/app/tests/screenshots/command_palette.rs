use std::sync::Arc;

use gpui::{App, Bounds, Entity, Pixels, point, px, size};
use omegaterm_app::application::open_list::OpenList;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::project_commands::{
    ProjectCommandsAvailability, ProjectCommandsEvent, ProjectCommandsResult,
    ProjectCommandsSnapshot, ScriptHook,
};
use omegaterm_engine::contract::worktrees::RepositoryPlace;

use crate::sample_events::{home, waiting_event};
use crate::sample_project::{cargo_command, cargo_source, package_command, package_source};
use crate::sample_window::sample_events;
use crate::scene::Scene;
use crate::support::press_in_window;

const POPUP: Bounds<Pixels> = Bounds {
    origin: point(px(250.0), px(48.0)),
    size: size(px(600.0), px(533.0)),
};

fn sample_snapshot(application: &Application) -> ProjectCommandsSnapshot {
    let active = application.project_commands().active().unwrap();
    let root = home().join("omegaTerm");
    let mut check = package_command(&root, "check", "pnpm format && pnpm lint");
    check.before_hook = Some(ScriptHook {
        name: "precheck".into(),
        body: "node scripts/check-runtime.mjs".into(),
    });
    let package_commands = vec![
        package_command(&root, "dev", "node scripts/run-cargo.mjs dev"),
        package_command(&root, "test", "tdeck"),
        check,
    ];
    let cargo_commands = vec![cargo_command(&root, "dev", "run --package omegaterm-app")];
    ProjectCommandsSnapshot {
        pane: active.pane,
        shell: active.shell.clone(),
        folder: active.folder.clone(),
        project_root: root.clone(),
        has_draft: false,
        availability: ProjectCommandsAvailability::Available(ProjectCommandsResult {
            sources: vec![
                package_source(&root, package_commands),
                cargo_source(&root, cargo_commands),
            ],
            notices: Vec::new(),
        }),
    }
}

fn repository_event(pane: PaneId, project: Option<&str>) -> Event {
    let place = project.map(|project| RepositoryPlace {
        project: project.into(),
        main_folder: home().join(project),
        folder: home().join(project),
        worktree: None,
    });
    Event::Pane {
        pane,
        event: PaneEvent::RepositoryChanged(place),
    }
}

fn open_palette(application: &Entity<Application>, cx: &mut App) {
    application.update(cx, |application, cx| {
        application.switch_list(OpenList::CommandPalette, cx);
        let round = application.project_commands().active().unwrap().round;
        let snapshot = Arc::new(sample_snapshot(application));
        let read = ProjectCommandsEvent::Read { round, snapshot };
        application.receive(Event::ProjectCommands(read), cx);
    });
}

fn choose(typed_keys: &'static str, application: &Entity<Application>, cx: &mut App) {
    open_palette(application, cx);
    press_in_window(typed_keys, cx);
    press_in_window("enter", cx);
}

fn focused_pane(application: &Application) -> PaneId {
    application.workspace().focused_pane().unwrap().id
}

fn restart_the_ages_of_the_panes(application: &Entity<Application>, cx: &mut App) {
    application.update(cx, |application, cx| {
        application.receive_all(sample_events(application), cx);
    });
}

fn change_repository(project: Option<&str>, application: &Entity<Application>, cx: &mut App) {
    application.update(cx, |application, cx| {
        let pane = focused_pane(application);
        application.receive(repository_event(pane, project), cx);
    });
}

fn show_command_palette(application: &Entity<Application>, cx: &mut App) {
    application.update(cx, |application, cx| {
        application.receive(waiting_event(focused_pane(application)), cx);
    });
    change_repository(Some("omegaTerm"), application, cx);
    choose("b i g", application, cx);
    choose("n e w space w", application, cx);
    choose("c h e", application, cx);
    restart_the_ages_of_the_panes(application, cx);
    change_repository(None, application, cx);
    open_palette(application, cx);
    press_in_window("down", cx);
}

#[test]
fn the_command_palette_looks_as_accepted() {
    Scene::of("command_palette", POPUP).assert_matches_in_both_themes(show_command_palette);
}
