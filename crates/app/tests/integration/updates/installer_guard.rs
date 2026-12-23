use std::fs;
use std::path::PathBuf;

use omegaterm_app::updates::helper::HelperCall;
use omegaterm_app::updates::installer_guard::{
    GuardedInstallation, HelperTask, InstallerGuard, LastAttempt,
};
use omegaterm_app::updates::saved_update::DownloadedUpdate;
use omegaterm_engine::agents::rule_updates::SignedFile;
use omegaterm_engine::folders::PersonalFolders;
use semver::Version;
use tempfile::TempDir;

use super::update_tester::{NEW_VERSION, RUNNING_VERSION};

struct GuardedApp {
    installation: GuardedInstallation,
    home: TempDir,
}

impl GuardedApp {
    fn new() -> Self {
        let home = TempDir::new().unwrap();
        let folders = PersonalFolders::in_home(home.path());
        folders.create().unwrap();
        let app = home.path().join("omegaTerm");
        fs::create_dir_all(app.join("shell")).unwrap();
        fs::write(app.join("omegaterm.exe"), "old program").unwrap();
        fs::write(app.join("shell/hooks"), "old hooks").unwrap();
        Self {
            installation: GuardedInstallation {
                guard: InstallerGuard::in_folders(&folders),
                program: app.join("omegaterm.exe"),
            },
            home,
        }
    }

    fn guard(&self) -> &InstallerGuard {
        &self.installation.guard
    }

    fn prepare(&self, installer: &[u8]) {
        let update = DownloadedUpdate {
            version: Version::parse(NEW_VERSION).unwrap(),
            signed: SignedFile {
                contents: installer.into(),
                signature: String::new(),
            },
        };
        self.guard().prepare(&update).unwrap();
    }

    fn last_attempt(&self) -> LastAttempt {
        self.guard().last_attempt(&RUNNING_VERSION).unwrap()
    }

    fn app_file(&self, name: &str) -> String {
        fs::read_to_string(self.home.path().join("omegaTerm").join(name)).unwrap()
    }

    fn has_old_version(&self) -> bool {
        self.app_file("omegaterm.exe") == "old program"
            && self.app_file("shell/hooks") == "old hooks"
    }

    fn files_of_the_update(&self) -> Vec<PathBuf> {
        let folder = self.guard().installer().parent().unwrap().to_path_buf();
        fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect()
    }
}

#[test]
fn an_installer_that_cannot_start_leaves_the_old_version_and_is_reported_once() {
    let app = GuardedApp::new();
    app.prepare(b"no program");

    app.installation.carry_out(HelperTask::Install).unwrap();

    assert!(app.has_old_version());
    assert!(!app.guard().previous_version().exists());
    assert_eq!(app.last_attempt(), LastAttempt::Failed);
    app.guard().clean_up().unwrap();
    assert_eq!(app.last_attempt(), LastAttempt::None);
    assert!(app.files_of_the_update().is_empty());
}

#[test]
fn a_new_version_that_runs_ends_the_attempt() {
    let app = GuardedApp::new();
    app.prepare(b"");
    let new_version = Version::parse(NEW_VERSION).unwrap();

    let attempt = app.guard().last_attempt(&new_version).unwrap();

    assert_eq!(attempt, LastAttempt::Installed);
}

#[test]
fn an_update_that_was_cut_off_is_undone_once() {
    let app = GuardedApp::new();
    app.prepare(b"");
    let kept = app.guard().previous_version();
    fs::create_dir_all(kept.join("shell")).unwrap();
    fs::write(kept.join("omegaterm.exe"), "old program").unwrap();
    fs::write(kept.join("shell/hooks"), "old hooks").unwrap();
    fs::write(&app.installation.program, "half a program").unwrap();
    assert_eq!(app.last_attempt(), LastAttempt::CutOff);

    app.guard().note_undoing(&RUNNING_VERSION).unwrap();
    assert_eq!(app.last_attempt(), LastAttempt::Failed);
    app.installation
        .carry_out(HelperTask::BringBackPreviousVersion)
        .unwrap();

    assert!(app.has_old_version());
    assert_eq!(app.last_attempt(), LastAttempt::Failed);
}

#[test]
fn the_helper_understands_the_arguments_it_is_started_with() {
    for task in [HelperTask::Install, HelperTask::BringBackPreviousVersion] {
        let call = HelperCall {
            task,
            program: "a folder/omegaterm.exe".into(),
        };
        let understood = HelperCall::from_arguments(call.clone().into_arguments());
        assert_eq!(understood, Some(call));
    }
    assert_eq!(HelperCall::from_arguments([]), None);
    assert_eq!(
        HelperCall::from_arguments(["--else".into(), "x".into()]),
        None
    );
}

#[cfg(unix)]
mod with_a_pretend_installer {
    use std::os::unix::fs::PermissionsExt as _;

    use super::*;

    const RUNNABLE: u32 = 0o700;

    fn install_with(script: &str) -> GuardedApp {
        let app = GuardedApp::new();
        let app_folder = app.home.path().join("omegaTerm");
        let script = format!("#!/bin/sh\ncd '{}'\n{script}\n", app_folder.display());
        app.prepare(script.as_bytes());
        let installer = app.guard().installer();
        fs::set_permissions(installer, fs::Permissions::from_mode(RUNNABLE)).unwrap();
        app.installation.carry_out(HelperTask::Install).unwrap();
        app
    }

    #[test]
    fn an_installer_that_finishes_replaces_the_old_version() {
        let app = install_with(r#"echo "$@" > arguments; printf 'new program' > omegaterm.exe"#);

        assert_eq!(app.app_file("arguments"), "/P /NS\n");
        assert_eq!(app.app_file("omegaterm.exe"), "new program");
        assert!(!app.guard().previous_version().exists());
    }

    #[test]
    fn an_installer_that_stops_halfway_is_undone() {
        let app = install_with("printf 'half' > omegaterm.exe; rm shell/hooks; exit 2");

        assert!(app.has_old_version());
        assert_eq!(app.last_attempt(), LastAttempt::Failed);
    }

    #[test]
    fn an_installer_that_leaves_no_program_is_undone() {
        let app = install_with("rm omegaterm.exe; exit 0");

        assert!(app.has_old_version());
    }
}
