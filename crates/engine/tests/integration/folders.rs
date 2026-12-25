use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::folders::{AppCopy, BundledFolders, PersonalFolders};
use tempfile::TempDir;

fn create_file(file: &Path) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, "").unwrap();
}

#[test]
fn everything_personal_lives_in_one_folder_of_the_home_folder() {
    let folders = PersonalFolders::in_home(Path::new("home"));
    let root = Path::new("home").join(".omegaterm");

    assert_eq!(folders.root(), root);
    assert_eq!(folders.settings_file(), root.join("settings.toml"));
    assert_eq!(folders.layout_file(), root.join("layout.toml"));
    assert_eq!(folders.input_fish_file(), root.join("input.fish"));
    assert_eq!(folders.saved_layouts(), root.join("layouts"));
    assert_eq!(folders.daily_snapshots(), root.join("snapshots/daily"));
    assert_eq!(folders.manual_snapshots(), root.join("snapshots/manual"));
    assert_eq!(folders.home(), Path::new("home"));
    assert_eq!(folders.own_agent_rules(), root.join("agents"));
    assert_eq!(folders.state_file(), root.join("data").join("state.toml"));
}

#[test]
fn creating_the_folders_twice_changes_nothing() {
    let home = TempDir::new().unwrap();
    let folders = PersonalFolders::in_home(home.path());

    folders.create().unwrap();
    fs::write(folders.settings_file(), "blur = false").unwrap();
    folders.create().unwrap();

    assert!(folders.logs().is_dir());
    assert!(folders.fish_configuration().is_dir());
    assert!(folders.fish_cache().is_dir());
    assert!(folders.fish_data().is_dir());
    assert!(folders.downloaded_agent_rules().is_dir());
    assert!(folders.downloaded_update().is_dir());
    assert_eq!(
        fs::read_to_string(folders.settings_file()).unwrap(),
        "blur = false"
    );
}

#[test]
fn each_pane_gets_its_own_message_folder() {
    let home = TempDir::new().unwrap();
    let folders = PersonalFolders::in_home(home.path());
    let pane = PaneId::from_number(12);

    let created = folders.create_pane_messages(pane).unwrap();
    assert_eq!(created, folders.pane_messages(pane));
    assert!(created.is_dir());

    folders.remove_pane_messages(pane).unwrap();
    assert!(!created.exists());
}

#[cfg(unix)]
#[test]
fn nobody_else_can_open_the_personal_folder() {
    use std::os::unix::fs::PermissionsExt;

    let home = TempDir::new().unwrap();
    let folders = PersonalFolders::in_home(home.path());
    folders.create().unwrap();

    let permissions = fs::metadata(folders.root()).unwrap().permissions();
    assert_eq!(permissions.mode() & 0o077, 0);
}

#[test]
fn a_program_from_the_repository_never_uses_the_folder_of_the_installed_app() {
    let this_test = env::current_exe().unwrap();
    assert_eq!(AppCopy::of_program(&this_test), AppCopy::Development);

    let folders = PersonalFolders::for_program(&this_test, Path::new("home"));

    assert_eq!(folders.root(), Path::new("home").join(".omegaterm-dev"));
}

#[test]
fn a_mac_app_packaged_in_the_repository_uses_the_folder_of_the_installed_app() {
    let repository = TempDir::new().unwrap();
    create_file(&repository.path().join("packaging/runtime/manifest.toml"));
    let program = repository
        .path()
        .join("target/packages/omegaTerm.app/Contents/MacOS/omegaterm");

    assert_eq!(AppCopy::of_program(&program), AppCopy::Installed);
}

#[test]
fn a_windows_app_is_installed_when_its_programs_are_beside_it() {
    let repository = TempDir::new().unwrap();
    create_file(&repository.path().join("packaging/runtime/manifest.toml"));
    let installation = repository.path().join("installed");
    fs::create_dir_all(installation.join("runtime")).unwrap();

    let copy = AppCopy::of_program(&installation.join("omegaterm.exe"));

    assert_eq!(copy, AppCopy::Installed);
}

#[test]
fn an_installed_app_whose_programs_were_lost_keeps_its_folder() {
    let installation = TempDir::new().unwrap();

    let copy = AppCopy::of_program(&installation.path().join("omegaterm.exe"));

    assert_eq!(copy, AppCopy::Installed);
}

#[test]
fn a_mac_app_keeps_its_files_in_resources() {
    let program = Path::new("Applications/omegaTerm.app/Contents/MacOS/omegaterm");
    let bundled = BundledFolders::for_program(program).unwrap();

    assert_eq!(
        bundled.root(),
        Path::new("Applications/omegaTerm.app/Contents/Resources")
    );
}

#[test]
fn an_installed_windows_app_keeps_its_files_beside_the_program() {
    let installation = TempDir::new().unwrap();
    fs::create_dir(installation.path().join("runtime")).unwrap();
    let program = installation.path().join("omegaterm.exe");

    let bundled = BundledFolders::for_program(&program).unwrap();
    assert_eq!(bundled.root(), installation.path());
}

#[test]
fn a_development_build_uses_the_repository() {
    let repository = TempDir::new().unwrap();
    create_file(&repository.path().join("packaging/runtime/manifest.toml"));
    let program = repository.path().join("target/debug/omegaterm");

    let bundled = BundledFolders::for_program(&program).unwrap();
    assert_eq!(bundled.root(), repository.path());
}

#[test]
fn a_program_without_its_files_is_noticed() {
    let elsewhere = TempDir::new().unwrap();

    assert_eq!(
        BundledFolders::for_program(&elsewhere.path().join("omegaterm")),
        None
    );
    assert_eq!(BundledFolders::for_program(&PathBuf::new()), None);
}

#[test]
fn the_bundled_folders_of_this_test_are_in_the_repository() {
    let bundled = BundledFolders::of_current_program().unwrap();
    let root = bundled.root();

    assert!(root.join("Cargo.lock").is_file());
    assert!(bundled.assets().is_dir());
    assert_eq!(bundled.shell_scripts(), root.join("shell"));
    assert_eq!(bundled.agents(), root.join("agents"));
    assert!(bundled.runtime().starts_with(root.join("runtime")));
    assert!(bundled.fish_program().starts_with(bundled.runtime()));
}

#[cfg(unix)]
#[test]
fn a_mac_needs_no_extra_library_folder() {
    let bundled = BundledFolders::of_current_program().unwrap();

    assert!(bundled.make_runtime_libraries_findable().is_ok());
}

#[cfg(windows)]
#[test]
fn the_newer_console_library_is_found_by_its_plain_name() {
    use windows::Win32::Foundation::MAX_PATH;
    use windows::Win32::System::LibraryLoader::{GetModuleFileNameW, LoadLibraryW};
    use windows::core::w;

    let bundled = BundledFolders::of_current_program().unwrap();
    bundled.make_runtime_libraries_findable().unwrap();

    let mut characters = vec![0; usize::try_from(MAX_PATH).unwrap()];
    let length = unsafe {
        let library = LoadLibraryW(w!("conpty.dll")).unwrap();
        GetModuleFileNameW(Some(library), &mut characters)
    };
    let length = usize::try_from(length).unwrap();
    let loaded = PathBuf::from(String::from_utf16_lossy(&characters[..length]));

    assert_eq!(
        fs::canonicalize(loaded).unwrap(),
        fs::canonicalize(bundled.runtime().join("conpty.dll")).unwrap()
    );
}
