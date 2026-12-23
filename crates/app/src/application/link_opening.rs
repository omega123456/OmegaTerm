use std::fs::{self, File, Metadata};
use std::io::Read as _;
use std::path::{Path, PathBuf};

use gpui::App;
use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::contract::snapshot::LinkTarget;

use super::state::Application;

const DOCUMENT_ENDINGS: [&str; 80] = [
    "7z", "aac", "adoc", "avi", "avif", "bib", "bmp", "bz2", "cfg", "conf", "css", "csv", "diff",
    "doc", "docx", "epub", "flac", "gif", "gz", "heic", "htm", "html", "ico", "ini", "jpeg", "jpg",
    "json", "json5", "jsonc", "jsonl", "key", "less", "lock", "log", "m4a", "m4v", "markdown",
    "md", "mkv", "mov", "mp3", "mp4", "ndjson", "numbers", "odp", "ods", "odt", "ogg", "pages",
    "patch", "pdf", "png", "ppt", "pptx", "rst", "rtf", "sass", "scss", "srt", "svg", "tar", "tex",
    "text", "tgz", "tif", "tiff", "toml", "tsv", "txt", "vtt", "wav", "webm", "webp", "xls",
    "xlsx", "xml", "xz", "yaml", "yml", "zip",
];
const SOURCE_ENDINGS: [&str; 34] = [
    "asm",
    "c",
    "cc",
    "clj",
    "cmake",
    "cpp",
    "cs",
    "cxx",
    "dart",
    "erl",
    "go",
    "gql",
    "graphql",
    "h",
    "hcl",
    "hh",
    "hpp",
    "hs",
    "java",
    "kt",
    "m",
    "ml",
    "mm",
    "nix",
    "properties",
    "proto",
    "rs",
    "scala",
    "sql",
    "svelte",
    "swift",
    "tf",
    "ts",
    "tsx",
];
const SOURCE_ENDINGS_THAT_WINDOWS_WOULD_RUN: [&str; 4] = ["cjs", "js", "jsx", "mjs"];
const RUNNABLE_BUNDLE_ENDINGS: [&str; 14] = [
    "action",
    "app",
    "appex",
    "bundle",
    "component",
    "kext",
    "mpkg",
    "pkg",
    "plugin",
    "prefpane",
    "saver",
    "service",
    "workflow",
    "xpc",
];
const BUNDLE_CONTENTS_FOLDER: &str = "Contents";
const ALIAS_FILE_START: &[u8] = b"book\0\0\0\0mark";

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LinkOpening {
    OpenAddress(String),
    OpenFile(PathBuf),
    ShowInFolder(PathBuf),
}

impl LinkOpening {
    pub fn of(target: &LinkTarget) -> Self {
        match target {
            LinkTarget::Address(address) => Self::OpenAddress(address.clone()),
            LinkTarget::File { path, .. } if only_shows_something(path) => {
                Self::OpenFile(path.clone())
            }
            LinkTarget::File { path, .. } => Self::ShowInFolder(path.clone()),
        }
    }
}

impl Application {
    pub fn open_link(&self, target: &LinkTarget, cx: &App) {
        self.system.open_link(LinkOpening::of(target), cx);
    }
}

fn only_shows_something(path: &Path) -> bool {
    let Ok(real_path) = path.canonicalize() else {
        return false;
    };
    let Ok(details) = fs::metadata(&real_path) else {
        return false;
    };
    let names = [path, &real_path];
    if details.is_dir() {
        return !names.into_iter().any(is_runnable_bundle);
    }
    let is_plain_file = details.is_file() && !is_executable(&details) && !is_alias(&real_path);
    is_plain_file && names.into_iter().all(is_named_like_a_document)
}

fn is_runnable_bundle(folder: &Path) -> bool {
    if Platform::current() == Platform::Windows {
        return false;
    }
    let has_bundle_ending =
        ending_of(folder).is_some_and(|ending| RUNNABLE_BUNDLE_ENDINGS.contains(&ending.as_str()));
    has_bundle_ending || folder.join(BUNDLE_CONTENTS_FOLDER).is_dir()
}

fn is_named_like_a_document(file: &Path) -> bool {
    let Some(ending) = ending_of(file) else {
        return true;
    };
    let ending = ending.as_str();
    let is_script_of_windows_only = SOURCE_ENDINGS_THAT_WINDOWS_WOULD_RUN.contains(&ending)
        && Platform::current() == Platform::Mac;
    DOCUMENT_ENDINGS.contains(&ending)
        || SOURCE_ENDINGS.contains(&ending)
        || is_script_of_windows_only
}

fn ending_of(path: &Path) -> Option<String> {
    let ending = path.extension()?;
    Some(ending.to_string_lossy().to_lowercase())
}

#[cfg(unix)]
fn is_executable(details: &Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt as _;

    const ANYONE_MAY_RUN_IT: u32 = 0o111;
    details.permissions().mode() & ANYONE_MAY_RUN_IT != 0
}

#[cfg(windows)]
const fn is_executable(_details: &Metadata) -> bool {
    false
}

fn is_alias(file: &Path) -> bool {
    let mut start = [0; ALIAS_FILE_START.len()];
    let could_be_read = File::open(file).and_then(|mut file| file.read_exact(&mut start));
    could_be_read.is_ok() && start == ALIAS_FILE_START
}
