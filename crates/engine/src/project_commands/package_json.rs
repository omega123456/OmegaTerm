use std::path::Path;

use serde_json::{Map, Value};

use crate::contract::project_commands::{
    PackageManager, ScriptHook, SourceNotice, SourceNoticeKind,
};

use super::local_paths::safe_regular_file;
use super::safety::{escape_control_characters, is_safe_command_name};

const LOCK_FILES: [(&str, PackageManager); 5] = [
    ("pnpm-lock.yaml", PackageManager::Pnpm),
    ("yarn.lock", PackageManager::Yarn),
    ("bun.lock", PackageManager::Bun),
    ("bun.lockb", PackageManager::Bun),
    ("package-lock.json", PackageManager::Npm),
];
const SHRINKWRAP_FILE: &str = "npm-shrinkwrap.json";
const UNREADABLE_MESSAGE: &str = "This file has a mistake in it and can't be read.";
const INVALID_SCRIPTS_MESSAGE: &str = "The scripts section could not be read.";
const SKIPPED_SCRIPT_MESSAGE: &str = "Some script entries were skipped because they are not text.";
const UNSUPPORTED_WORKSPACES_MESSAGE: &str =
    "The workspaces field uses a format omegaTerm can't read.";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PackageScript {
    pub name: String,
    pub is_safe_name: bool,
    pub body: String,
    pub before_hook: Option<ScriptHook>,
    pub after_hook: Option<ScriptHook>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ParsedPackageJson {
    pub scripts: Vec<PackageScript>,
    pub package_manager: Option<PackageManager>,
    pub workspace_patterns: Vec<String>,
    pub notices: Vec<SourceNotice>,
    pub workspace_notices: Vec<SourceNotice>,
}

pub fn parse_package_json(text: &str) -> ParsedPackageJson {
    let Ok(Value::Object(root)) = serde_json::from_str::<Value>(text) else {
        return ParsedPackageJson {
            notices: vec![SourceNotice {
                kind: SourceNoticeKind::Unreadable,
                message: UNREADABLE_MESSAGE.into(),
            }],
            ..ParsedPackageJson::default()
        };
    };
    let mut parsed = ParsedPackageJson {
        package_manager: root
            .get("packageManager")
            .and_then(Value::as_str)
            .and_then(parse_package_manager),
        ..ParsedPackageJson::default()
    };
    read_scripts(&root, &mut parsed);
    read_workspaces(&root, &mut parsed);
    parsed
}

fn read_scripts(root: &Map<String, Value>, parsed: &mut ParsedPackageJson) {
    let Some(scripts_value) = root.get("scripts") else {
        return;
    };
    let Some(scripts) = scripts_value.as_object() else {
        parsed.notices.push(SourceNotice {
            kind: SourceNoticeKind::Partial,
            message: INVALID_SCRIPTS_MESSAGE.into(),
        });
        return;
    };
    let mut skipped_non_string = false;
    for (name, value) in scripts {
        let Some(body) = value.as_str() else {
            skipped_non_string = true;
            continue;
        };
        let is_safe_name = is_safe_command_name(name);
        parsed.scripts.push(PackageScript {
            name: displayed_name(name, is_safe_name),
            is_safe_name,
            body: escape_control_characters(body),
            before_hook: find_hook(scripts, "pre", name),
            after_hook: find_hook(scripts, "post", name),
        });
    }
    if skipped_non_string {
        parsed.notices.push(SourceNotice {
            kind: SourceNoticeKind::Partial,
            message: SKIPPED_SCRIPT_MESSAGE.into(),
        });
    }
}

fn displayed_name(name: &str, is_safe_name: bool) -> String {
    if is_safe_name {
        return name.to_owned();
    }
    escape_control_characters(name)
}

fn find_hook(scripts: &Map<String, Value>, prefix: &str, name: &str) -> Option<ScriptHook> {
    let hook_name = format!("{prefix}{name}");
    let body = scripts.get(&hook_name)?.as_str()?;
    Some(ScriptHook {
        name: escape_control_characters(&hook_name),
        body: escape_control_characters(body),
    })
}

fn read_workspaces(root: &Map<String, Value>, parsed: &mut ParsedPackageJson) {
    let Some(workspaces) = root.get("workspaces") else {
        return;
    };
    let array = match workspaces {
        Value::Array(items) => Some(items),
        Value::Object(map) => map.get("packages").and_then(Value::as_array),
        _ => None,
    };
    let Some(items) = array else {
        parsed.workspace_notices.push(SourceNotice {
            kind: SourceNoticeKind::Partial,
            message: UNSUPPORTED_WORKSPACES_MESSAGE.into(),
        });
        return;
    };
    let mut had_non_string = false;
    for item in items {
        let Some(pattern) = item.as_str() else {
            had_non_string = true;
            continue;
        };
        let trimmed = pattern.trim();
        if !trimmed.is_empty() {
            parsed.workspace_patterns.push(trimmed.to_owned());
        }
    }
    if had_non_string {
        parsed.workspace_notices.push(SourceNotice {
            kind: SourceNoticeKind::Partial,
            message: UNSUPPORTED_WORKSPACES_MESSAGE.into(),
        });
    }
}

pub fn parse_package_manager(field: &str) -> Option<PackageManager> {
    let name = field.trim().split('@').next()?.trim().to_ascii_lowercase();
    match name.as_str() {
        "pnpm" => Some(PackageManager::Pnpm),
        "npm" => Some(PackageManager::Npm),
        "yarn" => Some(PackageManager::Yarn),
        "bun" => Some(PackageManager::Bun),
        _ => None,
    }
}

pub struct PackageManagerSearch<'search> {
    pub declared: Option<PackageManager>,
    pub root_declared: Option<PackageManager>,
    pub folder: &'search Path,
    pub boundary: &'search Path,
}

pub fn detect_package_manager(search: &PackageManagerSearch<'_>) -> PackageManager {
    if let Some(manager) = search.declared.or(search.root_declared) {
        return manager;
    }
    lock_file_manager(search.folder, search.boundary).unwrap_or(PackageManager::Npm)
}

fn lock_file_manager(folder: &Path, boundary: &Path) -> Option<PackageManager> {
    let mut current = folder;
    loop {
        if let Some(manager) = lock_file_in(current, boundary) {
            return Some(manager);
        }
        if current == boundary {
            return None;
        }
        current = current.parent()?;
    }
}

fn lock_file_in(folder: &Path, boundary: &Path) -> Option<PackageManager> {
    for (file_name, manager) in LOCK_FILES {
        if safe_regular_file(&folder.join(file_name), boundary).is_some() {
            return Some(manager);
        }
    }
    safe_regular_file(&folder.join(SHRINKWRAP_FILE), boundary).map(|_| PackageManager::Npm)
}
