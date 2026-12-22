use super::programs::RunningProgram;

const PROGRAM_EXTENSIONS: [&str; 7] = [".exe", ".cmd", ".bat", ".ps1", ".js", ".mjs", ".cjs"];
const PATH_SEPARATORS: [char; 2] = ['/', '\\'];
const OPTION_PREFIX: char = '-';
const END_OF_OPTIONS: &str = "--";
const PYTHON_NAME: &str = "python";
const PYTHON_WITHOUT_CONSOLE: &str = "pythonw";
const PYTHON_MODULE_OPTION: &str = "-m";
const PYTHON_TEXT_OPTION: &str = "-c";
const PYTHON_OPTIONS_WITH_VALUE: [&str; 2] = ["-W", "-X"];
const SCRIPT_TEXT_OPTIONS: [&str; 4] = ["-e", "--eval", "-p", "--print"];
const SCRIPT_OPTIONS_WITH_VALUE: [&str; 7] = [
    "-r",
    "--require",
    "--import",
    "--loader",
    "--experimental-loader",
    "-C",
    "--conditions",
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum LaunchedCode<'a> {
    Script(&'a str),
    PythonModule(&'a str),
    PythonText(&'a str),
}

#[derive(Clone, Copy)]
enum Runtime {
    JavaScript,
    Python,
}

impl Runtime {
    fn called(name: &str) -> Option<Self> {
        match name {
            "node" | "bun" => Some(Self::JavaScript),
            PYTHON_WITHOUT_CONSOLE => Some(Self::Python),
            _ => name
                .strip_prefix(PYTHON_NAME)
                .filter(|version| is_version(version))
                .map(|_| Self::Python),
        }
    }

    fn code_in(self, arguments: &[String]) -> Option<LaunchedCode<'_>> {
        match self {
            Self::JavaScript => script_in(arguments),
            Self::Python => python_code_in(arguments),
        }
    }
}

fn is_version(text: &str) -> bool {
    text.chars()
        .all(|character| character.is_ascii_digit() || character == '.')
}

pub(super) fn program_name(path: &str) -> String {
    let name = path
        .rsplit(PATH_SEPARATORS)
        .next()
        .unwrap_or_default()
        .trim()
        .to_lowercase();
    PROGRAM_EXTENSIONS
        .iter()
        .find_map(|extension| name.strip_suffix(extension))
        .map(str::to_owned)
        .unwrap_or(name)
}

pub(super) fn names_of(program: &RunningProgram) -> Vec<String> {
    let started_as = program.arguments.first();
    started_as
        .into_iter()
        .chain([&program.name])
        .map(|path| program_name(path))
        .collect()
}

pub(super) fn code_launched_by(program: &RunningProgram) -> Option<LaunchedCode<'_>> {
    let runtime = names_of(program)
        .iter()
        .find_map(|name| Runtime::called(name))?;
    let arguments = program.arguments.get(1..)?;
    runtime.code_in(arguments)
}

fn script_in(arguments: &[String]) -> Option<LaunchedCode<'_>> {
    let first = arguments.first()?.as_str();
    let rest = &arguments[1..];
    if first == END_OF_OPTIONS {
        return script_after_options(rest);
    }
    if SCRIPT_TEXT_OPTIONS.contains(&first) {
        return None;
    }
    if SCRIPT_OPTIONS_WITH_VALUE.contains(&first) {
        return script_in(rest.get(1..)?);
    }
    if first.starts_with(OPTION_PREFIX) {
        return script_in(rest);
    }
    Some(LaunchedCode::Script(first))
}

fn python_code_in(arguments: &[String]) -> Option<LaunchedCode<'_>> {
    let first = arguments.first()?.as_str();
    let rest = &arguments[1..];
    if first == END_OF_OPTIONS {
        return script_after_options(rest);
    }
    if first == PYTHON_MODULE_OPTION {
        return rest.first().map(|name| LaunchedCode::PythonModule(name));
    }
    if first == PYTHON_TEXT_OPTION {
        return rest.first().map(|text| LaunchedCode::PythonText(text));
    }
    if PYTHON_OPTIONS_WITH_VALUE.contains(&first) {
        return python_code_in(rest.get(1..)?);
    }
    if first.starts_with(OPTION_PREFIX) {
        return python_code_in(rest);
    }
    Some(LaunchedCode::Script(first))
}

fn script_after_options(arguments: &[String]) -> Option<LaunchedCode<'_>> {
    arguments.first().map(|path| LaunchedCode::Script(path))
}

pub(super) fn is_inside_folder(path: &str, folder: &str) -> bool {
    let path_parts = lowercase_parts(path);
    let folder_parts = lowercase_parts(folder);
    let parts_above_file = path_parts.len().saturating_sub(1);
    path_parts[..parts_above_file]
        .windows(folder_parts.len())
        .any(|parts| parts == folder_parts)
}

fn lowercase_parts(path: &str) -> Vec<String> {
    path.split(PATH_SEPARATORS)
        .filter(|part| !part.is_empty())
        .map(str::to_lowercase)
        .collect()
}
