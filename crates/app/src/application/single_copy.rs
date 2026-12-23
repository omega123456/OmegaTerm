use std::fs::{File, OpenOptions, TryLockError};
use std::path::PathBuf;
use std::time::SystemTime;
use std::{fs, io};

use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use omegaterm_engine::folders::PersonalFolders;
use omegaterm_engine::settings::watching::FileWatch;

const LOCK_FILE: &str = "running.lock";
const CALL_FILE: &str = "bring-to-front";

pub enum Start {
    OnlyCopy(Box<RunningCopy>),
    AnotherCopyIsOpen,
}

#[must_use = "another copy can start when this is dropped"]
pub struct RunningCopy {
    _lock: File,
    _watch: Option<FileWatch>,
    pub calls: UnboundedReceiver<()>,
}

pub fn claim(folders: &PersonalFolders) -> io::Result<Start> {
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(folders.data().join(LOCK_FILE))?;
    match lock.try_lock() {
        Ok(()) => Ok(Start::OnlyCopy(Box::new(RunningCopy::holding(
            lock, folders,
        )))),
        Err(TryLockError::WouldBlock) => {
            call_the_open_copy(folders)?;
            Ok(Start::AnotherCopyIsOpen)
        }
        Err(TryLockError::Error(problem)) => Err(problem),
    }
}

impl RunningCopy {
    fn holding(lock: File, folders: &PersonalFolders) -> Self {
        let (sender, calls) = unbounded();
        let watch = FileWatch::start(&call_file(folders), move || {
            let _ = sender.unbounded_send(());
        });
        Self {
            _lock: lock,
            _watch: watch
                .inspect_err(|problem| log::warn!("a second start can't be noticed: {problem}"))
                .ok(),
            calls,
        }
    }
}

fn call_file(folders: &PersonalFolders) -> PathBuf {
    folders.data().join(CALL_FILE)
}

fn call_the_open_copy(folders: &PersonalFolders) -> io::Result<()> {
    let_the_open_copy_come_to_the_front();
    fs::write(call_file(folders), format!("{:?}", SystemTime::now()))
}

#[cfg(windows)]
fn let_the_open_copy_come_to_the_front() {
    use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};

    let allowed = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
    if let Err(problem) = allowed {
        log::warn!("the open window may stay behind others: {problem}");
    }
}

#[cfg(not(windows))]
const fn let_the_open_copy_come_to_the_front() {}
