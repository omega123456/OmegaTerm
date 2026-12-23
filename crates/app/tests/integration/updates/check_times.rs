use std::time::{Duration, SystemTime};

use omegaterm_app::updates::check_times::{LastCheck, time_between};
use omegaterm_engine::contract::settings::UpdateChecks;
use omegaterm_engine::folders::PersonalFolders;
use tempfile::TempDir;

const AN_HOUR: Duration = Duration::from_hours(1);

#[test]
fn each_choice_has_its_own_interval() {
    let hours =
        |checks| time_between(checks).map(|interval| interval.as_secs() / AN_HOUR.as_secs());

    assert_eq!(hours(UpdateChecks::Off), None);
    assert_eq!(hours(UpdateChecks::Hourly), Some(1));
    assert_eq!(hours(UpdateChecks::FiveHours), Some(5));
    assert_eq!(hours(UpdateChecks::Daily), Some(24));
    assert_eq!(hours(UpdateChecks::Weekly), Some(168));
}

#[test]
fn the_time_of_the_last_check_survives_a_restart() {
    let home = TempDir::new().unwrap();
    let folders = PersonalFolders::in_home(home.path());
    folders.create().unwrap();
    let checked_at = SystemTime::UNIX_EPOCH + Duration::from_hours(400_000);
    let next_start = checked_at + Duration::from_hours(20);
    let a_day = Duration::from_hours(24);

    let before = LastCheck::in_folders(&folders).time_until_next(a_day, next_start);
    assert_eq!(before, Duration::ZERO);

    LastCheck::in_folders(&folders)
        .remember(checked_at)
        .unwrap();

    let last_check = LastCheck::in_folders(&folders);
    let after = last_check.time_until_next(a_day, next_start);
    assert_eq!(after, Duration::from_hours(4));
    assert_eq!(
        last_check.time_until_next(AN_HOUR, next_start),
        Duration::ZERO
    );
}
