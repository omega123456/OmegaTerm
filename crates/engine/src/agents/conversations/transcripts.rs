use std::fs;
use std::path::{Path, PathBuf};

const TRANSCRIPT_EXTENSION: &str = "jsonl";

pub fn transcript_in(projects_folder: &Path, conversation: &str) -> Option<PathBuf> {
    let file_name = format!("{conversation}.{TRANSCRIPT_EXTENSION}");
    fs::read_dir(projects_folder)
        .ok()?
        .filter_map(Result::ok)
        .map(|project| project.path().join(&file_name))
        .find(|transcript| transcript.is_file())
}
