use std::fs::{self, Permissions};
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use omegaterm_app::updates::app_replacement::{AppReplacement, MOVES_WITH_PUTTING_BACK};
use tempfile::TempDir;

const READ_ONLY_FOLDER: u32 = 0o555;
const WRITABLE_FOLDER: u32 = 0o755;
const PROGRAM: &str = "Contents/MacOS/omegaterm";

fn write_app(app: &Path, contents: &str) {
    let program = app.join(PROGRAM);
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    fs::write(program, contents).unwrap();
}

fn program_of(app: &Path) -> String {
    fs::read_to_string(app.join(PROGRAM)).unwrap()
}

fn installed_app(applications: &TempDir) -> PathBuf {
    let app = applications.path().join("omegaTerm.app");
    write_app(&app, "old");
    app
}

fn remove_read_only_app(app: &Path) {
    fs::set_permissions(app, Permissions::from_mode(WRITABLE_FOLDER)).unwrap();
    fs::remove_dir_all(app.parent().unwrap()).unwrap();
}

#[test]
fn the_new_app_takes_the_place_of_the_old_one() {
    let applications = TempDir::new().unwrap();
    let installed = installed_app(&applications);
    let replacement = AppReplacement::of(&installed).unwrap();
    write_app(&replacement.new_app(), "new");

    replacement.finish().unwrap();

    assert_eq!(program_of(&installed), "new");
}

#[test]
fn the_old_app_is_put_back_when_the_new_one_cannot_be_moved_in() {
    let applications = TempDir::new().unwrap();
    let installed = installed_app(&applications);
    let replacement = AppReplacement::of(&installed).unwrap();
    let new_app = replacement.new_app();
    write_app(&new_app, "new");
    fs::set_permissions(&new_app, Permissions::from_mode(READ_ONLY_FOLDER)).unwrap();

    let problem = replacement.finish().unwrap_err();

    assert_eq!(problem.kind(), ErrorKind::PermissionDenied);
    assert_eq!(program_of(&installed), "old");
    remove_read_only_app(&new_app);
}

#[test]
fn nothing_is_installed_when_there_is_no_old_app_to_replace() {
    let applications = TempDir::new().unwrap();
    let installed = applications.path().join("omegaTerm.app");
    let replacement = AppReplacement::of(&installed).unwrap();
    write_app(&replacement.new_app(), "new");

    let problem = replacement.finish().unwrap_err();

    assert_eq!(problem.kind(), ErrorKind::NotFound);
    assert!(!installed.exists());
}

struct ScriptedMoves {
    applications: TempDir,
    installed: PathBuf,
    new_app: PathBuf,
    old_app: PathBuf,
}

impl ScriptedMoves {
    fn new() -> Self {
        let applications = TempDir::new().unwrap();
        Self {
            installed: installed_app(&applications),
            new_app: applications.path().join("new app's folder"),
            old_app: applications.path().join("old app's folder"),
            applications,
        }
    }

    fn succeed(&self) -> bool {
        Command::new("/bin/sh")
            .arg("-c")
            .arg(MOVES_WITH_PUTTING_BACK)
            .arg("moves")
            .arg(&self.installed)
            .arg(&self.new_app)
            .arg(&self.old_app)
            .current_dir(self.applications.path())
            .status()
            .unwrap()
            .success()
    }
}

#[test]
fn moving_with_more_rights_installs_the_new_app() {
    let moves = ScriptedMoves::new();
    write_app(&moves.new_app, "new");

    assert!(moves.succeed());
    assert_eq!(program_of(&moves.installed), "new");
    assert_eq!(program_of(&moves.old_app), "old");
}

#[test]
fn moving_with_more_rights_puts_the_old_app_back() {
    let moves = ScriptedMoves::new();

    assert!(!moves.succeed());
    assert_eq!(program_of(&moves.installed), "old");
}
