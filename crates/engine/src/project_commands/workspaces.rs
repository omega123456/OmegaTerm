use std::collections::{HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use globset::{Glob, GlobSet, GlobSetBuilder};

use crate::contract::project_commands::{SourceNotice, SourceNoticeKind};

use super::local_paths::{BoundedReadError, read_bounded_file, safe_directory, safe_regular_file};

const PNPM_WORKSPACE_FILE: &str = "pnpm-workspace.yaml";
const PACKAGE_JSON_FILE: &str = "package.json";
const SKIPPED_DIRECTORIES: [&str; 17] = [
    "node_modules",
    ".git",
    "target",
    "dist",
    "build",
    "out",
    ".next",
    ".nuxt",
    ".turbo",
    ".cache",
    "vendor",
    ".venv",
    "venv",
    "__pycache__",
    ".pnpm-store",
    ".yarn",
    ".hg",
];
const UNSUPPORTED_YAML_MESSAGE: &str =
    "pnpm-workspace.yaml uses syntax omegaTerm can't read; some workspace packages may be missing.";
const UNREADABLE_YAML_MESSAGE: &str = "pnpm-workspace.yaml couldn't be read.";
const INVALID_PATTERN_MESSAGE: &str = "Some workspace patterns are not supported and were skipped.";
const WORKSPACE_LIMIT_MESSAGE: &str =
    "Workspace search stopped early because this repository has many folders.";
const TIME_LIMIT_MESSAGE: &str =
    "Reading workspace packages stopped early because it took too long.";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ParsedWorkspacePatterns {
    pub patterns: Vec<String>,
    pub notices: Vec<SourceNotice>,
}

pub struct WorkspaceSearch<'search> {
    pub root: &'search Path,
    pub package_json_patterns: &'search [String],
    pub already_read: &'search HashSet<PathBuf>,
    pub max_file_bytes: u64,
    pub max_directories: usize,
    pub max_packages: usize,
    pub deadline: Instant,
}

#[derive(Clone, Debug, Default)]
pub struct FoundWorkspacePackages {
    pub folders: Vec<PathBuf>,
    pub notices: Vec<SourceNotice>,
}

pub fn discover_workspace_packages(search: &WorkspaceSearch<'_>) -> FoundWorkspacePackages {
    let mut notices = Vec::new();
    let mut patterns =
        read_pnpm_workspace_patterns(search.root, search.max_file_bytes, &mut notices);
    patterns.extend(search.package_json_patterns.iter().cloned());
    if patterns.is_empty() {
        return FoundWorkspacePackages {
            folders: Vec::new(),
            notices,
        };
    }
    let compiled = compile_patterns(&patterns, &mut notices);
    if compiled.includes.is_empty() {
        return FoundWorkspacePackages {
            folders: Vec::new(),
            notices,
        };
    }
    let mut found = walk_workspace_folders(search, &compiled);
    notices.extend(found.notices);
    found.notices = notices;
    found
}

fn read_pnpm_workspace_patterns(
    root: &Path,
    max_file_bytes: u64,
    notices: &mut Vec<SourceNotice>,
) -> Vec<String> {
    let Some(file) = safe_regular_file(&root.join(PNPM_WORKSPACE_FILE), root) else {
        return Vec::new();
    };
    let text = match read_bounded_file(&file, max_file_bytes) {
        Ok(text) => text,
        Err(
            BoundedReadError::TooLarge
            | BoundedReadError::InvalidUtf8
            | BoundedReadError::Unreadable,
        ) => {
            notices.push(SourceNotice {
                kind: SourceNoticeKind::Partial,
                message: UNREADABLE_YAML_MESSAGE.into(),
            });
            return Vec::new();
        }
    };
    let parsed = parse_pnpm_workspace_yaml(&text);
    notices.extend(parsed.notices);
    parsed.patterns
}

pub fn parse_pnpm_workspace_yaml(text: &str) -> ParsedWorkspacePatterns {
    let mut state = YamlListReader::default();
    for raw_line in text.lines() {
        state.process_line(raw_line.trim_end_matches('\r'));
    }
    state.finish()
}

#[derive(Default)]
struct YamlListReader {
    in_packages: bool,
    packages_indent: usize,
    patterns: Vec<String>,
    has_unsupported: bool,
}

impl YamlListReader {
    fn process_line(&mut self, line: &str) {
        let stripped = strip_yaml_comment(line);
        let trimmed = stripped.trim();
        if trimmed.is_empty() || trimmed == "---" || trimmed == "..." {
            return;
        }
        let indent = leading_spaces(line);
        if self.in_packages && indent <= self.packages_indent && !trimmed.starts_with('-') {
            self.in_packages = false;
        }
        if !self.in_packages {
            self.check_packages_header(trimmed, indent);
            return;
        }
        self.read_package_item(trimmed);
    }

    fn check_packages_header(&mut self, trimmed: &str, indent: usize) {
        if indent != 0 {
            return;
        }
        let Some(after_key) = trimmed.strip_prefix("packages:") else {
            return;
        };
        let rest = after_key.trim();
        if rest.is_empty() {
            self.in_packages = true;
            self.packages_indent = indent;
            return;
        }
        self.read_inline_list(rest);
    }

    fn read_inline_list(&mut self, rest: &str) {
        let Some(inner) = rest
            .strip_prefix('[')
            .and_then(|value| value.strip_suffix(']'))
        else {
            self.has_unsupported = true;
            return;
        };
        for item in inner
            .split(',')
            .map(str::trim)
            .filter(|item| !item.is_empty())
        {
            self.push_scalar(item);
        }
    }

    fn read_package_item(&mut self, trimmed: &str) {
        let Some(after_dash) = trimmed.strip_prefix('-') else {
            self.has_unsupported = true;
            return;
        };
        let has_separator = after_dash.is_empty() || after_dash.starts_with(' ');
        if !has_separator {
            self.has_unsupported = true;
            return;
        }
        self.push_scalar(after_dash.trim());
    }

    fn push_scalar(&mut self, raw: &str) {
        if raw.is_empty() || is_unsupported_yaml_scalar(raw) {
            self.has_unsupported = true;
            return;
        }
        let Some(value) = unquote_yaml_scalar(raw) else {
            self.has_unsupported = true;
            return;
        };
        if !value.is_empty() {
            self.patterns.push(value);
        }
    }

    fn finish(self) -> ParsedWorkspacePatterns {
        let notices = self
            .has_unsupported
            .then(|| SourceNotice {
                kind: SourceNoticeKind::Partial,
                message: UNSUPPORTED_YAML_MESSAGE.into(),
            })
            .into_iter()
            .collect();
        ParsedWorkspacePatterns {
            patterns: self.patterns,
            notices,
        }
    }
}

fn leading_spaces(line: &str) -> usize {
    line.chars()
        .take_while(|character| *character == ' ')
        .count()
}

fn is_unsupported_yaml_scalar(raw: &str) -> bool {
    let starts_unsupported = raw.starts_with('&')
        || raw.starts_with('*')
        || raw.starts_with('|')
        || raw.starts_with('>')
        || raw.starts_with('{')
        || raw.starts_with('[')
        || raw.starts_with("<<");
    starts_unsupported || raw.contains(": ")
}

fn unquote_yaml_scalar(raw: &str) -> Option<String> {
    if let Some(inner) = raw.strip_prefix('\'') {
        let body = inner.strip_suffix('\'')?;
        return Some(body.replace("''", "'"));
    }
    if let Some(inner) = raw.strip_prefix('"') {
        let body = inner.strip_suffix('"')?;
        return (!body.contains('\\')).then(|| body.to_owned());
    }
    Some(raw.to_owned())
}

fn strip_yaml_comment(line: &str) -> &str {
    let mut quote: Option<char> = None;
    for (position, character) in line.char_indices() {
        if let Some(open) = quote {
            quote = (character != open).then_some(open);
            continue;
        }
        if matches!(character, '\'' | '"') {
            quote = Some(character);
            continue;
        }
        if character == '#' {
            return &line[..position];
        }
    }
    line
}

struct CompiledWorkspaceGlobs {
    includes: GlobSet,
    excludes: GlobSet,
}

fn compile_patterns(
    patterns: &[String],
    notices: &mut Vec<SourceNotice>,
) -> CompiledWorkspaceGlobs {
    let mut builders = GlobBuilders::new();
    let mut had_invalid = false;
    for raw in patterns {
        let (is_exclusion, body) = split_negation(raw);
        let Some(normalized) = normalize_glob_pattern(body) else {
            had_invalid = true;
            continue;
        };
        let Ok(glob) = Glob::new(&normalized) else {
            had_invalid = true;
            continue;
        };
        builders.add(glob, is_exclusion);
    }
    if had_invalid {
        notices.push(SourceNotice {
            kind: SourceNoticeKind::Partial,
            message: INVALID_PATTERN_MESSAGE.into(),
        });
    }
    builders.build()
}

struct GlobBuilders {
    includes: GlobSetBuilder,
    excludes: GlobSetBuilder,
}

impl GlobBuilders {
    fn new() -> Self {
        Self {
            includes: GlobSetBuilder::new(),
            excludes: GlobSetBuilder::new(),
        }
    }

    fn add(&mut self, glob: Glob, is_exclusion: bool) {
        if is_exclusion {
            self.excludes.add(glob);
            return;
        }
        self.includes.add(glob);
    }

    fn build(self) -> CompiledWorkspaceGlobs {
        CompiledWorkspaceGlobs {
            includes: self.includes.build().unwrap_or_else(|_| GlobSet::empty()),
            excludes: self.excludes.build().unwrap_or_else(|_| GlobSet::empty()),
        }
    }
}

fn split_negation(pattern: &str) -> (bool, &str) {
    match pattern.trim().strip_prefix('!') {
        Some(rest) => (true, rest),
        None => (false, pattern.trim()),
    }
}

fn normalize_glob_pattern(pattern: &str) -> Option<String> {
    let cleaned = pattern
        .trim()
        .trim_start_matches("./")
        .trim_end_matches('/');
    let is_unsafe = cleaned.is_empty()
        || cleaned.starts_with('/')
        || cleaned.starts_with('\\')
        || cleaned.contains("..")
        || cleaned.contains(':');
    (!is_unsafe).then(|| cleaned.replace('\\', "/"))
}

struct WorkspaceWalker<'walk> {
    search: &'walk WorkspaceSearch<'walk>,
    globs: &'walk CompiledWorkspaceGlobs,
    queue: VecDeque<PathBuf>,
    visited_count: usize,
    folders: Vec<PathBuf>,
    notices: Vec<SourceNotice>,
    seen_folders: HashSet<PathBuf>,
}

impl WorkspaceWalker<'_> {
    fn visit_children(&mut self, folder: &Path) {
        for child in sorted_child_directories(folder, self.search.root) {
            self.visit_child(child);
        }
    }

    fn visit_child(&mut self, child: PathBuf) {
        let Some(relative_posix) = relative_posix_path(&child, self.search.root) else {
            return;
        };
        if self.globs.excludes.is_match(&relative_posix) {
            return;
        }
        let is_new_package = self.globs.includes.is_match(&relative_posix)
            && has_unread_package_json(&child, self.search.root, self.search.already_read)
            && self.seen_folders.insert(child.clone());
        if is_new_package {
            self.folders.push(child.clone());
        }
        self.queue.push_back(child);
    }
}

fn walk_workspace_folders(
    search: &WorkspaceSearch<'_>,
    globs: &CompiledWorkspaceGlobs,
) -> FoundWorkspacePackages {
    let mut walker = WorkspaceWalker {
        search,
        globs,
        queue: VecDeque::from([search.root.to_path_buf()]),
        visited_count: 0,
        folders: Vec::new(),
        notices: Vec::new(),
        seen_folders: HashSet::new(),
    };
    while let Some(folder) = walker.queue.pop_front() {
        if Instant::now() >= walker.search.deadline {
            walker.notices.push(partial_notice(TIME_LIMIT_MESSAGE));
            break;
        }
        let hit_limit = walker.visited_count >= walker.search.max_directories
            || walker.folders.len() >= walker.search.max_packages;
        if hit_limit {
            walker.notices.push(partial_notice(WORKSPACE_LIMIT_MESSAGE));
            break;
        }
        walker.visited_count += 1;
        walker.visit_children(&folder);
    }
    FoundWorkspacePackages {
        folders: walker.folders,
        notices: walker.notices,
    }
}

fn sorted_child_directories(folder: &Path, root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut children: Vec<PathBuf> = entries
        .flatten()
        .filter(|entry| !is_skipped_directory(&entry.file_name()))
        .filter_map(|entry| safe_directory(&entry.path(), root))
        .collect();
    children.sort();
    children
}

fn is_skipped_directory(name: &std::ffi::OsStr) -> bool {
    name.to_str()
        .is_some_and(|name| SKIPPED_DIRECTORIES.contains(&name))
}

fn relative_posix_path(path: &Path, root: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    let parts: Vec<&str> = relative
        .components()
        .filter_map(|component| component.as_os_str().to_str())
        .collect();
    (!parts.is_empty()).then(|| parts.join("/"))
}

fn has_unread_package_json(folder: &Path, root: &Path, already_read: &HashSet<PathBuf>) -> bool {
    let Some(file) = safe_regular_file(&folder.join(PACKAGE_JSON_FILE), root) else {
        return false;
    };
    !already_read.contains(&file)
}

fn partial_notice(message: &str) -> SourceNotice {
    SourceNotice {
        kind: SourceNoticeKind::Partial,
        message: message.into(),
    }
}
