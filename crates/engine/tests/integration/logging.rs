use std::fs;
use std::path::{Path, PathBuf};
use std::thread;

use omegaterm_engine::folders::PersonalFolders;
use omegaterm_engine::logging;
use tempfile::TempDir;

const LOG_LIMIT_BYTES: u64 = 1_000_000;
const LONG_MESSAGE_BYTES: usize = 100_000;
const MESSAGES_BEYOND_EVERY_FILE: usize = 60;
const FILES_KEPT: usize = 4;

struct Home {
    folders: PersonalFolders,
    _files: TempDir,
}

fn temporary_home() -> Home {
    let files = TempDir::new().unwrap();
    let folders = PersonalFolders::in_home(files.path());
    folders.create().unwrap();
    Home {
        folders,
        _files: files,
    }
}

fn files_in(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect()
}

#[test]
fn only_useful_messages_reach_the_log() {
    let home = temporary_home();
    let running_log = logging::start(&home.folders).unwrap();

    log::info!(target: "omegaterm_engine", "the engine started");
    log::debug!(target: "omegaterm_engine", "a detail of the engine");
    log::info!(target: "some_library", "a detail of a library");
    log::warn!(target: "some_library", "a warning of a library");
    log::logger().flush();

    let log_file = files_in(&home.folders.logs()).remove(0);
    let text = fs::read_to_string(log_file).unwrap();
    assert!(text.contains("the engine started"));
    assert!(text.contains("a warning of a library"));
    assert!(!text.contains("a detail of"));
    drop(running_log);
}

#[test]
fn the_log_never_grows_beyond_its_limit() {
    let home = temporary_home();
    let running_log = logging::start(&home.folders).unwrap();
    let long_message = "x".repeat(LONG_MESSAGE_BYTES);

    for _ in 0..MESSAGES_BEYOND_EVERY_FILE {
        log::info!(target: "omegaterm_engine", "{long_message}");
    }
    log::logger().flush();
    drop(running_log);

    let sizes: Vec<u64> = files_in(&home.folders.logs())
        .iter()
        .map(|file| fs::metadata(file).unwrap().len())
        .collect();
    let largest_allowed = LOG_LIMIT_BYTES + u64::try_from(2 * LONG_MESSAGE_BYTES).unwrap();
    assert!(sizes.len() <= FILES_KEPT);
    assert!(sizes.iter().all(|size| *size <= largest_allowed));
}

#[test]
fn a_crash_leaves_a_note_without_the_message() {
    let home = temporary_home();
    logging::leave_note_on_crash(&home.folders);

    let crashed = thread::spawn(|| panic!("could not draw `password hunter2`")).join();
    assert!(crashed.is_err());

    let note = fs::read_to_string(logging::crash_note_file(&home.folders)).unwrap();
    assert!(note.contains("logging.rs"));
    assert!(note.contains(env!("CARGO_PKG_VERSION")));
    assert!(!note.contains("hunter2"));
}
