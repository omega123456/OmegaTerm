use std::backtrace::Backtrace;
use std::env::consts::{ARCH, OS};
use std::fs;
use std::panic::{self, PanicHookInfo};
use std::path::PathBuf;

use flexi_logger::{
    Cleanup, Criterion, DeferredNow, FileSpec, FlexiLoggerError, Logger, LoggerHandle, Naming,
    detailed_format,
};

use crate::folders::PersonalFolders;

const LOG_LEVELS: &str = "warn, omegaterm_app=info, omegaterm_engine=info";
const LOG_FILE_NAME: &str = "omegaterm";
const LOG_FILE_LIMIT_BYTES: u64 = 1_000_000;
const OLD_LOG_FILE_COUNT: usize = 3;
const CRASH_NOTE_NAME: &str = "last-crash.txt";

#[must_use = "logging stops when this is dropped"]
pub struct RunningLog {
    _handle: LoggerHandle,
}

pub fn start(folders: &PersonalFolders) -> Result<RunningLog, FlexiLoggerError> {
    let file = FileSpec::default()
        .directory(folders.logs())
        .basename(LOG_FILE_NAME);
    let handle = Logger::try_with_str(LOG_LEVELS)?
        .log_to_file(file)
        .format(detailed_format)
        .append()
        .rotate(
            Criterion::Size(LOG_FILE_LIMIT_BYTES),
            Naming::Numbers,
            Cleanup::KeepLogFiles(OLD_LOG_FILE_COUNT),
        )
        .start()?;
    Ok(RunningLog { _handle: handle })
}

pub fn crash_note_file(folders: &PersonalFolders) -> PathBuf {
    folders.logs().join(CRASH_NOTE_NAME)
}

pub fn leave_note_on_crash(folders: &PersonalFolders) {
    let note_file = crash_note_file(folders);
    let usual_hook = panic::take_hook();
    panic::set_hook(Box::new(move |crash| {
        let _ = fs::write(&note_file, crash_note(crash));
        usual_hook(crash);
    }));
}

fn crash_note(crash: &PanicHookInfo<'_>) -> String {
    let version = env!("CARGO_PKG_VERSION");
    let written = DeferredNow::new().format_rfc3339();
    let place = crash
        .location()
        .map(ToString::to_string)
        .unwrap_or_default();
    let calls = Backtrace::force_capture();
    format!(
        "omegaTerm {version} on {OS} {ARCH} stopped at {written}\nin {place}\n\n\
         The message is left out because it could contain text from the terminal.\n\n{calls}\n"
    )
}
