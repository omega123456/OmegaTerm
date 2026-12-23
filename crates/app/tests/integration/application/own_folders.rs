use std::fs;
use std::path::PathBuf;
use std::thread;

use omegaterm_app::application::own_folders::{AppIdentity, has_its_files, prepare};
use omegaterm_app::application::single_copy::{Start, claim};
use omegaterm_engine::folders::{AppCopy, PersonalFolders};
use omegaterm_engine::logging;
use tempfile::TempDir;

struct Computer {
    files: TempDir,
}

impl Computer {
    fn new() -> Self {
        let files = TempDir::new().unwrap();
        let marker = files
            .path()
            .join("repository/packaging/runtime/manifest.toml");
        fs::create_dir_all(marker.parent().unwrap()).unwrap();
        fs::write(marker, "").unwrap();
        fs::create_dir_all(files.path().join("installed/runtime")).unwrap();
        Self { files }
    }

    fn program_of(&self, copy: AppCopy) -> PathBuf {
        let program = match copy {
            AppCopy::Installed => "installed/omegaterm",
            AppCopy::Development => "repository/target/debug/omegaterm",
        };
        self.files.path().join(program)
    }

    fn prepare(&self, copy: AppCopy) -> PersonalFolders {
        prepare(&self.program_of(copy), self.files.path()).unwrap()
    }

    fn assert_never_used(&self, copy: AppCopy) {
        let folders = PersonalFolders::of_copy(copy, self.files.path());
        assert!(!folders.root().exists(), "{copy:?} was used");
    }
}

fn assert_start_stays_in_own_folder(copy: AppCopy, other_copy: AppCopy) {
    let computer = Computer::new();

    let folders = computer.prepare(copy);
    let crashed_before_the_log = thread::spawn(|| panic!("an early crash")).join();
    let running_copy = claim(&folders).unwrap();
    let running_log = logging::start(&folders).unwrap();
    log::info!(target: "omegaterm_app", "the first line");
    log::logger().flush();

    assert!(crashed_before_the_log.is_err());
    assert!(logging::crash_note_file(&folders).is_file());
    assert_eq!(fs::read_dir(folders.logs()).unwrap().count(), 2);
    computer.assert_never_used(other_copy);
    drop(running_log);
    drop(running_copy);
}

#[test]
fn a_development_start_writes_nothing_into_the_folder_of_the_installed_app() {
    assert_start_stays_in_own_folder(AppCopy::Development, AppCopy::Installed);
}

#[test]
fn an_installed_start_writes_nothing_into_the_folder_of_the_development_app() {
    assert_start_stays_in_own_folder(AppCopy::Installed, AppCopy::Development);
}

#[test]
fn both_copies_can_be_open_at_the_same_time() {
    let computer = Computer::new();

    let installed = claim(&computer.prepare(AppCopy::Installed)).unwrap();
    let development = claim(&computer.prepare(AppCopy::Development)).unwrap();

    assert!(matches!(installed, Start::OnlyCopy(_)));
    assert!(matches!(development, Start::OnlyCopy(_)));
}

#[test]
fn the_system_keeps_the_notifications_of_the_copies_apart() {
    let computer = Computer::new();

    let installed = AppIdentity::of_program(&computer.program_of(AppCopy::Installed));
    let development = AppIdentity::of_program(&computer.program_of(AppCopy::Development));

    assert_eq!(installed.identifier, "com.omegaterm.app");
    assert_ne!(development.identifier, installed.identifier);
    assert_ne!(development.name, installed.name);
}

#[test]
fn a_program_that_belongs_to_no_copy_is_recognised() {
    let computer = Computer::new();

    assert!(has_its_files(&computer.program_of(AppCopy::Installed)));
    assert!(has_its_files(&computer.program_of(AppCopy::Development)));
    assert!(!has_its_files(&computer.files.path().join("omegaterm")));
}
