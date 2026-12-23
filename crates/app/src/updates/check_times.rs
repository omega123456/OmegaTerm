use std::fs;
use std::io;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use omegaterm_engine::contract::settings::UpdateChecks;
use omegaterm_engine::folders::PersonalFolders;

const LAST_CHECK_FILE: &str = "last-check";

#[derive(Clone, Debug)]
pub struct LastCheck {
    file: PathBuf,
}

impl LastCheck {
    pub fn in_folders(folders: &PersonalFolders) -> Self {
        Self {
            file: folders.downloaded_update().join(LAST_CHECK_FILE),
        }
    }

    pub fn remember(&self, now: SystemTime) -> io::Result<()> {
        let seconds = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        fs::write(&self.file, seconds.to_string())
    }

    pub fn time_until_next(&self, interval: Duration, now: SystemTime) -> Duration {
        let Some(last_check) = self.time() else {
            return Duration::ZERO;
        };
        now.duration_since(last_check)
            .map_or(Duration::ZERO, |elapsed| interval.saturating_sub(elapsed))
    }

    fn time(&self) -> Option<SystemTime> {
        let seconds = fs::read_to_string(&self.file).ok()?.trim().parse().ok()?;
        UNIX_EPOCH.checked_add(Duration::from_secs(seconds))
    }
}

pub const fn time_between(checks: UpdateChecks) -> Option<Duration> {
    match checks {
        UpdateChecks::Off => None,
        UpdateChecks::Hourly => Some(Duration::from_hours(1)),
        UpdateChecks::FiveHours => Some(Duration::from_hours(5)),
        UpdateChecks::Daily => Some(Duration::from_hours(24)),
        UpdateChecks::Weekly => Some(Duration::from_hours(24 * 7)),
    }
}
