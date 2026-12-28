use std::path::Path;

use omegaterm_engine::contract::project_commands::{
    PackageManager, ProjectCommand, ProjectCommandSource, ProjectCommandSourceKind,
    SourcePlacement, ToolAvailability,
};

const PACKAGE_FILE: &str = "package.json";
const CARGO_FILE: &str = ".cargo/config.toml";

pub fn package_command(folder: &Path, name: &str, body: &str) -> ProjectCommand {
    ProjectCommand {
        source_kind: ProjectCommandSourceKind::PackageJson(PackageManager::Pnpm),
        ..command_in(
            folder,
            PACKAGE_FILE,
            Script {
                name,
                body,
                program: "pnpm run",
            },
        )
    }
}

pub fn cargo_command(folder: &Path, name: &str, body: &str) -> ProjectCommand {
    ProjectCommand {
        source_kind: ProjectCommandSourceKind::CargoConfig,
        ..command_in(
            folder,
            CARGO_FILE,
            Script {
                name,
                body,
                program: "cargo",
            },
        )
    }
}

pub fn package_source(folder: &Path, commands: Vec<ProjectCommand>) -> ProjectCommandSource {
    ProjectCommandSource {
        file: folder.join(PACKAGE_FILE),
        label: PACKAGE_FILE.into(),
        working_folder: folder.to_path_buf(),
        kind: ProjectCommandSourceKind::PackageJson(PackageManager::Pnpm),
        placement: SourcePlacement::CurrentFolder,
        notices: Vec::new(),
        commands,
    }
}

pub fn cargo_source(folder: &Path, commands: Vec<ProjectCommand>) -> ProjectCommandSource {
    ProjectCommandSource {
        file: folder.join(CARGO_FILE),
        label: CARGO_FILE.into(),
        kind: ProjectCommandSourceKind::CargoConfig,
        ..package_source(folder, commands)
    }
}

struct Script<'script> {
    name: &'script str,
    body: &'script str,
    program: &'script str,
}

fn command_in(folder: &Path, file: &str, script: Script<'_>) -> ProjectCommand {
    let invocation = format!("{} {}", script.program, script.name);
    ProjectCommand {
        name: script.name.into(),
        is_safe_name: true,
        source_file: folder.join(file),
        source_label: file.into(),
        working_folder: folder.to_path_buf(),
        source_kind: ProjectCommandSourceKind::CargoConfig,
        placement: SourcePlacement::CurrentFolder,
        subtitle: Some(script.body.into()),
        definition: Some(script.body.into()),
        before_hook: None,
        after_hook: None,
        required_arguments: Vec::new(),
        insert_invocation: Some(invocation.clone()),
        insert_disabled_reason: None,
        launch_invocation: Some(invocation),
        tool_availability: ToolAvailability::Available,
    }
}
