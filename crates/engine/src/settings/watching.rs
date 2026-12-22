use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use notify::{Config, Event, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher};

use super::replace_file::real_file;

#[must_use = "watching stops when this is dropped"]
pub struct FileWatch {
    _watcher: RecommendedWatcher,
}

impl FileWatch {
    pub fn start(file: &Path, on_change: impl Fn() + Send + 'static) -> notify::Result<Self> {
        let names = names_of(file);
        let on_event = move |event: notify::Result<Event>| {
            call_if_concerned(&event, &names, &on_change);
        };
        let config = Config::default().with_event_kinds(EventKindMask::CORE);
        let mut watcher = RecommendedWatcher::new(on_event, config)?;
        for folder in folders_of(file) {
            watcher.watch(&folder, RecursiveMode::NonRecursive)?;
        }
        Ok(Self { _watcher: watcher })
    }
}

fn call_if_concerned(
    event: &notify::Result<Event>,
    names: &BTreeSet<OsString>,
    on_change: &impl Fn(),
) {
    if may_concern(event, names) {
        on_change();
    }
}

fn names_of(file: &Path) -> BTreeSet<OsString> {
    [file, &real_file(file)]
        .iter()
        .filter_map(|path| path.file_name())
        .map(OsString::from)
        .collect()
}

fn folders_of(file: &Path) -> BTreeSet<PathBuf> {
    let linked_folder = file.parent().map(real_file);
    let real_folder = real_file(file).parent().map(real_file);
    linked_folder.into_iter().chain(real_folder).collect()
}

fn may_concern(event: &notify::Result<Event>, names: &BTreeSet<OsString>) -> bool {
    let Ok(event) = event else {
        return true;
    };
    let has_name = |path: &PathBuf| path.file_name().is_some_and(|name| names.contains(name));
    event.need_rescan() || event.paths.iter().any(has_name)
}
