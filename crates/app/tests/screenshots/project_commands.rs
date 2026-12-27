use std::sync::Arc;

use gpui::{App, Bounds, Entity, Pixels, point, px, size};
use omegaterm_app::application::open_list::OpenList;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::activity::PaneActivity;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::project_commands::{
    PackageManager, ProjectCommand, ProjectCommandSource, ProjectCommandSourceKind,
    ProjectCommandsAvailability, ProjectCommandsEvent, ProjectCommandsResult,
    ProjectCommandsSnapshot, ScriptHook, SourcePlacement, ToolAvailability,
};

use crate::sample_events::home;
use crate::scene::Scene;

const POPUP: Bounds<Pixels> = Bounds {
    origin: point(px(220.0), px(32.0)),
    size: size(px(660.0), px(444.0)),
};

fn package_command(root: &std::path::Path, name: &str, body: &str) -> ProjectCommand {
    ProjectCommand {
        name: name.into(),
        is_safe_name: true,
        source_file: root.join("package.json"),
        source_label: "package.json".into(),
        working_folder: root.to_path_buf(),
        source_kind: ProjectCommandSourceKind::PackageJson(PackageManager::Pnpm),
        placement: SourcePlacement::CurrentFolder,
        subtitle: Some(body.into()),
        definition: Some(body.into()),
        before_hook: None,
        after_hook: None,
        required_arguments: Vec::new(),
        insert_invocation: Some(format!("pnpm run {name}")),
        insert_disabled_reason: None,
        launch_invocation: Some(format!("pnpm run {name}")),
        tool_availability: ToolAvailability::Available,
    }
}

fn cargo_command(root: &std::path::Path) -> ProjectCommand {
    ProjectCommand {
        name: "dev".into(),
        is_safe_name: true,
        source_file: root.join(".cargo/config.toml"),
        source_label: ".cargo/config.toml".into(),
        working_folder: root.to_path_buf(),
        source_kind: ProjectCommandSourceKind::CargoConfig,
        placement: SourcePlacement::CurrentFolder,
        subtitle: Some("run --package omegaterm-app".into()),
        definition: Some("cargo run --package omegaterm-app".into()),
        before_hook: None,
        after_hook: None,
        required_arguments: Vec::new(),
        insert_invocation: Some("cargo dev".into()),
        insert_disabled_reason: None,
        launch_invocation: Some("cargo dev".into()),
        tool_availability: ToolAvailability::Available,
    }
}

fn sample_snapshot(application: &Application) -> ProjectCommandsSnapshot {
    let active = application.project_commands().active().unwrap();
    let root = home().join("omegaTerm");
    let mut test_command = package_command(&root, "test", "tdeck");
    test_command.before_hook = Some(ScriptHook {
        name: "pretest".into(),
        body: "node scripts/check-runtime.mjs".into(),
    });
    let sources = vec![
        ProjectCommandSource {
            file: root.join("package.json"),
            label: "package.json".into(),
            working_folder: root.clone(),
            kind: ProjectCommandSourceKind::PackageJson(PackageManager::Pnpm),
            placement: SourcePlacement::CurrentFolder,
            notices: Vec::new(),
            commands: vec![
                package_command(&root, "dev", "node scripts/run-cargo.mjs dev"),
                test_command,
                package_command(&root, "check", "pnpm format && pnpm lint"),
            ],
        },
        ProjectCommandSource {
            file: root.join(".cargo/config.toml"),
            label: ".cargo/config.toml".into(),
            working_folder: root.clone(),
            kind: ProjectCommandSourceKind::CargoConfig,
            placement: SourcePlacement::CurrentFolder,
            notices: Vec::new(),
            commands: vec![cargo_command(&root)],
        },
    ];
    ProjectCommandsSnapshot {
        pane: active.pane,
        shell: active.shell.clone(),
        folder: active.folder.clone(),
        project_root: root,
        has_draft: false,
        availability: ProjectCommandsAvailability::Available(ProjectCommandsResult {
            sources,
            notices: Vec::new(),
        }),
    }
}

fn show_project_commands(application: &Entity<Application>, cx: &mut App) {
    application.update(cx, |application, cx| {
        if let Some(pane) = application.workspace().focused_pane().map(|pane| pane.id) {
            application.receive(
                Event::Pane {
                    pane,
                    event: PaneEvent::ActivityChanged(PaneActivity::WaitingForCommand),
                },
                cx,
            );
        }
        application.switch_list(OpenList::ProjectCommands, cx);
        let round = application.project_commands().active().unwrap().round;
        let snapshot = sample_snapshot(application);
        application.receive(
            Event::ProjectCommands(ProjectCommandsEvent::Read {
                round,
                snapshot: Arc::new(snapshot),
            }),
            cx,
        );
    });
}

#[test]
fn the_centered_project_commands_popup_looks_as_accepted() {
    Scene::of("project_commands", POPUP).assert_matches_in_both_themes(show_project_commands);
}
