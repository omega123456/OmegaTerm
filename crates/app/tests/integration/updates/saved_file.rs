use std::fs;

use omegaterm_app::updates::saved_update::{SavedUpdate, UpdateDescription};
use omegaterm_engine::folders::PersonalFolders;
use semver::Version;
use tempfile::TempDir;

struct SavedInHome {
    saved: SavedUpdate,
    _home: TempDir,
}

fn saved_in_new_home() -> SavedInHome {
    let home = TempDir::new().unwrap();
    let folders = PersonalFolders::in_home(home.path());
    folders.create().unwrap();
    SavedInHome {
        saved: SavedUpdate::in_folders(&folders),
        _home: home,
    }
}

fn description() -> UpdateDescription {
    UpdateDescription {
        version: Version::new(0, 4, 0),
        signature: "signature".into(),
    }
}

#[test]
fn taking_an_update_removes_it() {
    let SavedInHome { saved, _home } = saved_in_new_home();
    saved.write_package(b"package").unwrap();
    saved.finish(&description()).unwrap();

    let update = saved.take().unwrap().unwrap();

    assert_eq!(update.version, Version::new(0, 4, 0));
    assert_eq!(update.signed.contents, b"package");
    assert_eq!(update.signed.signature, "signature");
    assert!(!saved.package_file().exists());
    assert!(saved.take().unwrap().is_none());
}

#[test]
fn an_unfinished_download_is_removed_and_not_used() {
    let SavedInHome { saved, _home } = saved_in_new_home();
    saved.write_package(b"half").unwrap();

    assert!(saved.take().unwrap().is_none());
    assert!(!saved.package_file().exists());
}

#[test]
fn an_unreadable_description_is_reported_once() {
    let SavedInHome { saved, _home } = saved_in_new_home();
    fs::write(saved.description_file(), "not a description").unwrap();

    assert!(saved.take().is_err());
    assert!(saved.take().unwrap().is_none());
}
