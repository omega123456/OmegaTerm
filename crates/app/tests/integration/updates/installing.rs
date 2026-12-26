use std::fs;
use std::path::Path;

use omegaterm_app::updates::installation::Installation;
use omegaterm_app::updates::installer_guard::InstallerGuard;
use omegaterm_app::updates::publisher::UpdatePublisher;
use omegaterm_app::updates::saved_update::{DownloadedUpdate, SavedUpdate, UpdateDescription};
use omegaterm_app::updates::start::{InstalledCopy, StartStep, running_version};
use omegaterm_app::window::update_stage::UpdateStage;
use omegaterm_engine::agents::rule_updates::SignedFile;
use omegaterm_engine::folders::PersonalFolders;
use semver::Version;
use tempfile::TempDir;
use url::Url;

use super::signed_package::Signer;
use super::update_tester::{NEW_VERSION, RUNNING_VERSION, package_name};

struct TestCopy {
    copy: InstalledCopy,
    signer: Signer,
    folders: PersonalFolders,
    home: TempDir,
}

fn program_in(home: &Path) -> std::path::PathBuf {
    if cfg!(windows) {
        return home.join("omegaTerm").join("omegaterm.exe");
    }
    home.join("omegaTerm.app/Contents/MacOS/omegaterm")
}

fn write_program(home: &Path, contents: &str) {
    let program = program_in(home);
    let folder = program.parent().unwrap();
    fs::create_dir_all(folder).unwrap();
    fs::write(folder.join("uninstall.exe"), "").unwrap();
    fs::write(&program, contents).unwrap();
}

fn downloaded(version: &str) -> DownloadedUpdate {
    DownloadedUpdate {
        version: Version::parse(version).unwrap(),
        signed: SignedFile {
            contents: b"installer".into(),
            signature: String::new(),
        },
    }
}

impl TestCopy {
    fn new() -> Self {
        let home = TempDir::new().unwrap();
        write_program(home.path(), "old");
        let folders = PersonalFolders::in_home(home.path());
        folders.create().unwrap();
        let signer = Signer::new();
        let copy = InstalledCopy {
            installation: Installation::of_program(&program_in(home.path())).unwrap(),
            publisher: UpdatePublisher {
                feed: Url::parse("http://127.0.0.1/latest.json").unwrap(),
                key: signer.public_key(),
            },
            version: RUNNING_VERSION,
        };
        Self {
            copy,
            signer,
            folders,
            home,
        }
    }

    fn save(&self, version: &str, signed: &SignedFile) {
        let saved = SavedUpdate::in_folders(&self.folders);
        saved.write_package(&signed.contents).unwrap();
        saved
            .finish(&UpdateDescription {
                version: Version::parse(version).unwrap(),
                signature: signed.signature.clone(),
            })
            .unwrap();
    }

    fn start(&self) -> StartStep {
        self.copy.install_saved_update(&self.folders)
    }

    fn program(&self) -> String {
        fs::read_to_string(program_in(self.home.path())).unwrap()
    }

    fn has_saved_update(&self) -> bool {
        let saved = SavedUpdate::in_folders(&self.folders);
        saved.description_file().exists() || saved.package_file().exists()
    }
}

#[test]
fn a_program_outside_an_installation_is_never_replaced() {
    let folder = TempDir::new().unwrap();
    assert_eq!(
        Installation::of_program(&folder.path().join("target/debug/omegaterm")),
        None
    );
}

#[test]
fn a_test_program_does_not_count_as_installed() {
    assert!(InstalledCopy::of_current_program().unwrap().is_none());
    assert_eq!(
        running_version().unwrap().to_string(),
        env!("CARGO_PKG_VERSION")
    );
}

#[test]
fn nothing_happens_without_a_saved_update() {
    assert_eq!(TestCopy::new().start(), StartStep::default());
}

#[test]
fn a_saved_update_changed_after_the_download_is_refused_once() {
    let test = TestCopy::new();
    let mut signed = test.signer.sign(b"new", &package_name(NEW_VERSION));
    signed.contents.push(b'!');
    test.save(NEW_VERSION, &signed);

    assert_eq!(test.start(), StartStep::OpenWindow(UpdateStage::Failed));
    assert_eq!(test.program(), "old");
    assert!(!test.has_saved_update());
    assert_eq!(test.start(), StartStep::default());
}

#[test]
fn a_saved_update_with_another_version_number_is_refused() {
    let test = TestCopy::new();
    let signed = test.signer.sign(b"older", &package_name("0.2.0"));
    test.save(NEW_VERSION, &signed);

    assert_eq!(test.start(), StartStep::OpenWindow(UpdateStage::Failed));
    assert_eq!(test.program(), "old");
}

#[test]
fn a_saved_update_that_is_not_newer_is_deleted() {
    for version in ["0.3.0", "0.2.0"] {
        let test = TestCopy::new();
        test.save(version, &test.signer.sign(b"same", &package_name(version)));

        assert_eq!(test.start(), StartStep::default(), "{version}");
        assert!(!test.has_saved_update(), "{version}");
        assert_eq!(test.program(), "old", "{version}");
    }
}

#[test]
fn an_update_that_did_not_change_the_version_is_reported_once_and_not_repeated() {
    let test = TestCopy::new();
    let guard = InstallerGuard::in_folders(&test.folders);
    guard.prepare(&downloaded(NEW_VERSION)).unwrap();

    assert_eq!(test.start(), StartStep::OpenWindow(UpdateStage::Failed));
    assert!(!guard.installer().exists());
    assert_eq!(test.start(), StartStep::default());
}

#[test]
fn an_update_that_changed_the_version_is_not_mentioned() {
    let test = TestCopy::new();
    let guard = InstallerGuard::in_folders(&test.folders);
    guard
        .prepare(&downloaded(&RUNNING_VERSION.to_string()))
        .unwrap();

    assert_eq!(test.start(), StartStep::default());
    assert!(!guard.installer().exists());
}

#[cfg(target_os = "macos")]
mod on_the_mac {
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt as _;
    use std::process::Command;

    use super::*;

    const READ_ONLY_FOLDER: u32 = 0o555;
    const WRITABLE_FOLDER: u32 = 0o755;

    fn archive_with_program(contents: &str) -> Vec<u8> {
        let folder = TempDir::new().unwrap();
        write_program(folder.path(), contents);
        let archive = folder.path().join("archive.tar.gz");
        let status = Command::new("/usr/bin/tar")
            .arg("--no-mac-metadata")
            .arg("-czf")
            .arg(&archive)
            .arg("-C")
            .arg(folder.path())
            .arg("omegaTerm.app")
            .status()
            .unwrap();
        assert!(status.success());
        fs::read(archive).unwrap()
    }

    fn archive_of_an_app_that_cannot_be_moved() -> Vec<u8> {
        let folder = TempDir::new().unwrap();
        write_program(folder.path(), "new");
        let app = folder.path().join("omegaTerm.app");
        fs::set_permissions(&app, Permissions::from_mode(READ_ONLY_FOLDER)).unwrap();
        let archive = folder.path().join("archive.tar.gz");
        let status = Command::new("/usr/bin/tar")
            .arg("--no-mac-metadata")
            .arg("--no-recursion")
            .arg("-czf")
            .arg(&archive)
            .arg("-C")
            .arg(folder.path())
            .arg("omegaTerm.app/Contents/MacOS/omegaterm")
            .arg("omegaTerm.app")
            .status()
            .unwrap();
        assert!(status.success());
        fs::set_permissions(&app, Permissions::from_mode(WRITABLE_FOLDER)).unwrap();
        fs::read(archive).unwrap()
    }

    #[test]
    fn an_update_that_cannot_be_moved_in_leaves_the_old_version_working() {
        let test = TestCopy::new();
        let archive = archive_of_an_app_that_cannot_be_moved();
        test.save(
            NEW_VERSION,
            &test.signer.sign(&archive, &package_name(NEW_VERSION)),
        );

        assert_eq!(test.start(), StartStep::OpenWindow(UpdateStage::Failed));
        assert_eq!(test.program(), "old");
        assert_eq!(test.start(), StartStep::default());
    }

    #[test]
    fn a_folder_with_a_previous_version_is_removed_and_the_app_opens() {
        let test = TestCopy::new();
        let planted = InstallerGuard::in_folders(&test.folders).previous_version();
        fs::create_dir_all(&planted).unwrap();
        fs::write(planted.join("omegaterm"), "planted").unwrap();

        assert_eq!(test.start(), StartStep::default());
        assert!(!planted.exists());
        assert_eq!(test.program(), "old");
    }

    #[test]
    fn a_saved_update_replaces_the_app_once() {
        let test = TestCopy::new();
        let archive = archive_with_program("new");
        test.save(
            NEW_VERSION,
            &test.signer.sign(&archive, &package_name(NEW_VERSION)),
        );

        let installed = StartStep::OpenNewVersion(test.copy.installation.clone());
        assert_eq!(test.start(), installed);
        assert_eq!(test.program(), "new");
        assert!(!test.has_saved_update());
        assert_eq!(test.start(), StartStep::default());
    }

    #[test]
    fn a_signed_file_that_is_no_app_leaves_the_old_version_working() {
        let test = TestCopy::new();
        let signed = test.signer.sign(b"no archive", &package_name(NEW_VERSION));
        test.save(NEW_VERSION, &signed);

        assert_eq!(test.start(), StartStep::OpenWindow(UpdateStage::Failed));
        assert_eq!(test.program(), "old");
        assert!(!test.has_saved_update());
    }
}
