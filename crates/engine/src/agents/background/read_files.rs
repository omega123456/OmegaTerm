use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::de::DeserializeOwned;

const LARGEST_FILE: u64 = 16 * 1024 * 1024;

pub(super) struct ReadFiles<Content> {
    files: HashMap<PathBuf, ReadFile<Content>>,
}

struct ReadFile<Content> {
    stamp: FileStamp,
    content: Option<Content>,
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct FileStamp {
    changed: Option<SystemTime>,
    length: u64,
}

impl FileStamp {
    fn of(file: &Path) -> Option<Self> {
        let facts = fs::metadata(file).ok()?;
        let stamp = Self {
            changed: facts.modified().ok(),
            length: facts.len(),
        };
        let can_be_read = facts.is_file() && stamp.length <= LARGEST_FILE;
        can_be_read.then_some(stamp)
    }
}

impl<Content> Default for ReadFiles<Content> {
    fn default() -> Self {
        Self {
            files: HashMap::new(),
        }
    }
}

impl<Content: Clone + DeserializeOwned> ReadFiles<Content> {
    pub(super) fn content_of(&mut self, file: &Path) -> Option<Content> {
        let Some(stamp) = FileStamp::of(file) else {
            self.files.remove(file);
            return None;
        };
        let is_unchanged = self
            .files
            .get(file)
            .is_some_and(|known| known.stamp == stamp);
        if !is_unchanged {
            let content = read(file);
            self.files.insert(file.into(), ReadFile { stamp, content });
        }
        self.files.get(file)?.content.clone()
    }
}

fn read<Content: DeserializeOwned>(file: &Path) -> Option<Content> {
    let text = fs::read(file).ok()?;
    serde_json::from_slice(&text).ok()
}
