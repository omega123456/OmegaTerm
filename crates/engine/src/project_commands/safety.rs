use std::path::{Component, Path, PathBuf};

use crate::contract::project_commands::{PackageManager, ProjectCommandSourceKind};
use crate::contract::shells::ShellId;
use crate::shells::names::{quoted_for_fish, quoted_for_posix};

const SAFE_NAME_PUNCTUATION: &str = ":._-/@";
const SAFE_PATH_PUNCTUATION: &str = "._-/\\";
const UNSAFE_CMD_CHARACTERS: &str = "\"%!\r\n";
const CARGO_CROSS_FOLDER_REASON: &str =
    "Cargo aliases can't run in another folder without changing this pane's folder.";
const UNSAFE_NAME_REASON: &str =
    "This name has characters omegaTerm won't put on the command line.";
const UNQUOTABLE_PATH_REASON: &str = "This folder path can't be safely quoted for this shell.";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommandInvocations {
    pub insert_invocation: Option<String>,
    pub insert_disabled_reason: Option<String>,
    pub launch_invocation: Option<String>,
}

pub struct InvocationInput<'input> {
    pub name: &'input str,
    pub is_safe_name: bool,
    pub source_kind: ProjectCommandSourceKind,
    pub source_file: &'input Path,
    pub working_folder: &'input Path,
    pub pane_folder: &'input Path,
    pub shell: &'input ShellId,
    pub has_required_arguments: bool,
}

pub fn is_safe_command_name(name: &str) -> bool {
    let starts_with_dash = name.starts_with('-');
    let all_allowed = name.chars().all(is_safe_name_character);
    !name.is_empty() && !starts_with_dash && all_allowed
}

fn is_safe_name_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || SAFE_NAME_PUNCTUATION.contains(character)
}

pub fn escape_control_characters(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        append_escaped_character(&mut escaped, character);
    }
    escaped
}

fn append_escaped_character(output: &mut String, character: char) {
    match character {
        '\n' => output.push_str("\\n"),
        '\r' => output.push_str("\\r"),
        '\t' => output.push_str("\\t"),
        character if is_misleading_character(character) => {
            let code = u32::from(character);
            output.push_str(&format!("\\u{{{code:04x}}}"));
        }
        character => output.push(character),
    }
}

fn is_misleading_character(character: char) -> bool {
    let is_bidi = matches!(
        character,
        '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
    );
    character.is_control() || is_bidi
}

pub fn build_invocations(input: &InvocationInput<'_>) -> CommandInvocations {
    if !input.is_safe_name {
        return CommandInvocations {
            insert_invocation: None,
            insert_disabled_reason: Some(UNSAFE_NAME_REASON.into()),
            launch_invocation: None,
        };
    }
    let same_folder_command = same_folder_invocation(input.source_kind, input.name);
    let launch_invocation = (!input.has_required_arguments).then(|| same_folder_command.clone());
    let is_same_folder = folders_match(input.pane_folder, input.working_folder);
    if is_same_folder {
        let insert = with_argument_space(same_folder_command, input.has_required_arguments);
        return CommandInvocations {
            insert_invocation: Some(insert),
            insert_disabled_reason: None,
            launch_invocation,
        };
    }
    cross_folder_invocations(input, launch_invocation)
}

fn cross_folder_invocations(
    input: &InvocationInput<'_>,
    launch_invocation: Option<String>,
) -> CommandInvocations {
    if matches!(input.source_kind, ProjectCommandSourceKind::CargoConfig) {
        return CommandInvocations {
            insert_invocation: None,
            insert_disabled_reason: Some(CARGO_CROSS_FOLDER_REASON.into()),
            launch_invocation,
        };
    }
    let Some(command) = cross_folder_command(input) else {
        return CommandInvocations {
            insert_invocation: None,
            insert_disabled_reason: Some(UNQUOTABLE_PATH_REASON.into()),
            launch_invocation,
        };
    };
    CommandInvocations {
        insert_invocation: Some(with_argument_space(command, input.has_required_arguments)),
        insert_disabled_reason: None,
        launch_invocation,
    }
}

fn same_folder_invocation(kind: ProjectCommandSourceKind, name: &str) -> String {
    match kind {
        ProjectCommandSourceKind::PackageJson(manager) => {
            format!("{} run {name}", manager.program())
        }
        ProjectCommandSourceKind::Makefile => format!("make {name}"),
        ProjectCommandSourceKind::Justfile => format!("just {name}"),
        ProjectCommandSourceKind::CargoConfig => format!("cargo {name}"),
    }
}

fn cross_folder_command(input: &InvocationInput<'_>) -> Option<String> {
    let dir_path = relative_argument(input.pane_folder, input.working_folder)?;
    let quoted_dir = quote_for_shell(&dir_path, input.shell)?;
    let name = input.name;
    match input.source_kind {
        ProjectCommandSourceKind::PackageJson(PackageManager::Pnpm) => {
            Some(format!("pnpm --dir {quoted_dir} run {name}"))
        }
        ProjectCommandSourceKind::PackageJson(PackageManager::Npm) => {
            Some(format!("npm --prefix {quoted_dir} run {name}"))
        }
        ProjectCommandSourceKind::PackageJson(PackageManager::Yarn) => {
            Some(format!("yarn --cwd {quoted_dir} run {name}"))
        }
        ProjectCommandSourceKind::PackageJson(PackageManager::Bun) => {
            Some(format!("bun run --cwd {quoted_dir} {name}"))
        }
        ProjectCommandSourceKind::Makefile => Some(format!("make -C {quoted_dir} {name}")),
        ProjectCommandSourceKind::Justfile => {
            let file_path = relative_argument(input.pane_folder, input.source_file)?;
            let quoted_file = quote_for_shell(&file_path, input.shell)?;
            Some(format!(
                "just --justfile {quoted_file} --working-directory {quoted_dir} {name}"
            ))
        }
        ProjectCommandSourceKind::CargoConfig => None,
    }
}

fn with_argument_space(mut command: String, has_required_arguments: bool) -> String {
    if has_required_arguments {
        command.push(' ');
    }
    command
}

pub fn folders_match(first: &Path, second: &Path) -> bool {
    if first == second {
        return true;
    }
    let (Ok(first), Ok(second)) = (first.canonicalize(), second.canonicalize()) else {
        return false;
    };
    first == second
}

pub fn relative_path(from: &Path, to: &Path) -> Option<PathBuf> {
    let from_parts: Vec<Component<'_>> = from.components().collect();
    let to_parts: Vec<Component<'_>> = to.components().collect();
    let first_from = from_parts.first()?;
    let first_to = to_parts.first()?;
    if first_from != first_to {
        return None;
    }
    let shared = from_parts
        .iter()
        .zip(&to_parts)
        .take_while(|(left, right)| left == right)
        .count();
    let mut relative = PathBuf::new();
    for _ in shared..from_parts.len() {
        relative.push("..");
    }
    for component in &to_parts[shared..] {
        relative.push(component.as_os_str());
    }
    if relative.as_os_str().is_empty() {
        return Some(PathBuf::from("."));
    }
    Some(relative)
}

fn relative_argument(from: &Path, to: &Path) -> Option<String> {
    let relative = relative_path(from, to)?;
    let text = relative.to_str()?;
    if text.starts_with('-') {
        return Some(format!("./{text}"));
    }
    Some(text.to_owned())
}

pub fn quote_for_shell(text: &str, shell: &ShellId) -> Option<String> {
    if text.is_empty() || text.chars().any(is_misleading_character) {
        return None;
    }
    let is_plain = text.chars().all(|character| {
        character.is_ascii_alphanumeric() || SAFE_PATH_PUNCTUATION.contains(character)
    });
    if is_plain {
        return Some(text.to_owned());
    }
    match shell {
        ShellId::Zsh | ShellId::Bash | ShellId::GitBash | ShellId::Wsl(_) => {
            Some(quoted_for_posix(text))
        }
        ShellId::Fish => Some(quoted_for_fish(text)),
        ShellId::PowerShell | ShellId::PowerShell7 => Some(quoted_for_powershell(text)),
        ShellId::Cmd => quoted_for_cmd(text),
    }
}

fn quoted_for_powershell(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

fn quoted_for_cmd(text: &str) -> Option<String> {
    let has_unsafe_cmd = text
        .chars()
        .any(|character| UNSAFE_CMD_CHARACTERS.contains(character));
    (!has_unsafe_cmd).then(|| format!("\"{text}\""))
}

pub fn has_no_control_characters(text: &str) -> bool {
    !text.is_empty() && !text.chars().any(is_misleading_character)
}
