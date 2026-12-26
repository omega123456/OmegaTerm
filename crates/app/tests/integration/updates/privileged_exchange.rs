use std::fs::{self, Permissions};
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use omegaterm_app::updates::privileged_exchange::{
    PrivilegedExchange, RUN_AS_ADMINISTRATOR, identity_of_release, signature_of_release,
};
use semver::Version;
use tempfile::TempDir;

const ANY_PROGRAM: &str = "/usr/bin/true";
const PROGRAM: &str = "Contents/MacOS/omegaterm";
const VERSION_FILE: &str = "Contents/Resources/version";
const DESCRIPTION: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
    <key>CFBundleIdentifier</key>
    <string>com.omegaterm.app</string>
    <key>CFBundleExecutable</key>
    <string>omegaterm</string>
    <key>CFBundleShortVersionString</key>
    <string>1.10.0</string>
</dict>
</plist>
"#;
const VERSION: Version = Version::new(1, 10, 0);
const OLDER_VERSION: Version = Version::new(1, 9, 0);
const NEWER_VERSION: Version = Version::new(1, 11, 0);
const EVERYBODY_MAY_WRITE: u32 = 0o777;
const ONLY_THE_OWNER_MAY_WRITE: u32 = 0o755;
const PERMISSION_BITS: u32 = 0o7777;
const WITH_ADMINISTRATOR_RIGHTS: &str = " with administrator privileges";

struct Computer {
    folder: TempDir,
}

impl Computer {
    fn new() -> Self {
        let computer = Self {
            folder: TempDir::new().unwrap(),
        };
        fs::create_dir(computer.temporary_folder()).unwrap();
        write_app(&computer.installed_app(), "old");
        write_signed_app(&computer.new_app(), "new");
        computer
    }

    fn installed_app(&self) -> PathBuf {
        self.folder
            .path()
            .join("everybody's apps/omega \"Term\".app")
    }

    fn new_app(&self) -> PathBuf {
        self.folder.path().join("it's new, $(exit) `exit` \\ é.app")
    }

    fn temporary_folder(&self) -> PathBuf {
        self.folder.path().join("temporary files")
    }

    fn exchange(&self) -> PrivilegedExchange {
        PrivilegedExchange {
            installed_app: self.installed_app(),
            new_app: self.new_app(),
            needed_signature: identity_of_release(&VERSION),
            temporary_folder: self.temporary_folder(),
        }
    }

    fn installed_version(&self) -> String {
        version_of(&self.installed_app())
    }

    fn assert_installed_and_cleaned_up(&self, version: &str) {
        assert_eq!(self.installed_version(), version);
        let leftovers = fs::read_dir(self.temporary_folder()).unwrap().count();
        assert_eq!(leftovers, 0);
    }

    fn assert_old_app_stays(&self, output: &Output) {
        assert!(!output.status.success());
        self.assert_installed_and_cleaned_up("old");
    }
}

fn write_app(app: &Path, version: &str) {
    fs::create_dir_all(app.join(PROGRAM).parent().unwrap()).unwrap();
    fs::create_dir_all(app.join(VERSION_FILE).parent().unwrap()).unwrap();
    fs::copy(ANY_PROGRAM, app.join(PROGRAM)).unwrap();
    fs::write(app.join("Contents/Info.plist"), DESCRIPTION).unwrap();
    fs::write(app.join(VERSION_FILE), version).unwrap();
}

fn write_signed_app(app: &Path, version: &str) {
    write_app(app, version);
    let signing = Command::new("/usr/bin/codesign")
        .args(["--force", "--sign", "-"])
        .arg(app)
        .output()
        .unwrap();
    assert!(signing.status.success(), "{}", errors_of(&signing));
}

fn is_signature_valid(app: &Path) -> bool {
    Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(app)
        .status()
        .unwrap()
        .success()
}

fn version_of(app: &Path) -> String {
    fs::read_to_string(app.join(VERSION_FILE)).unwrap()
}

fn errors_of(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

fn permissions_of(path: &Path) -> u32 {
    fs::metadata(path).unwrap().mode() & PERMISSION_BITS
}

fn run(exchange: PrivilegedExchange) -> Output {
    run_with_stand_in("", exchange)
}

fn run_with_stand_in(stand_in: &str, exchange: PrivilegedExchange) -> Output {
    let mut arguments = exchange.shell_arguments();
    let script = arguments[0].to_str().unwrap();
    arguments[0] = format!("{stand_in}\n{script}").into();
    Command::new("/bin/sh")
        .arg("-c")
        .args(arguments)
        .output()
        .unwrap()
}

#[test]
fn a_correctly_signed_app_takes_the_place_of_the_old_one() {
    let computer = Computer::new();

    let output = run(computer.exchange());

    assert!(output.status.success(), "{}", errors_of(&output));
    computer.assert_installed_and_cleaned_up("new");
    assert!(is_signature_valid(&computer.installed_app()));
}

#[test]
fn the_new_app_gets_the_owner_of_the_old_one_and_nobody_else_can_change_it() {
    let computer = Computer::new();
    let program = computer.new_app().join(PROGRAM);
    fs::set_permissions(program, Permissions::from_mode(EVERYBODY_MAY_WRITE)).unwrap();
    let old_app = fs::metadata(computer.installed_app()).unwrap();

    let output = run_with_stand_in("umask 0", computer.exchange());

    assert!(output.status.success(), "{}", errors_of(&output));
    let program = computer.installed_app().join(PROGRAM);
    let new_program = fs::metadata(&program).unwrap();
    assert_eq!(new_program.uid(), old_app.uid());
    assert_eq!(new_program.gid(), old_app.gid());
    assert_eq!(permissions_of(&program), ONLY_THE_OWNER_MAY_WRITE);
}

#[test]
fn an_app_changed_after_signing_is_refused() {
    let computer = Computer::new();
    fs::write(computer.new_app().join(VERSION_FILE), "changed").unwrap();

    computer.assert_old_app_stays(&run(computer.exchange()));
}

#[test]
fn an_app_changed_after_the_check_is_installed_as_it_was_checked() {
    let computer = Computer::new();
    let version_file = computer.new_app().join(VERSION_FILE);
    let changing = r#"codesign() {
        /usr/bin/codesign "$@" && echo changed > "$new_app/Contents/Resources/version"
    }"#;

    let output = run_with_stand_in(changing, computer.exchange());

    assert!(output.status.success(), "{}", errors_of(&output));
    assert_eq!(fs::read_to_string(version_file).unwrap(), "changed\n");
    computer.assert_installed_and_cleaned_up("new");
}

#[test]
fn an_app_signed_by_somebody_else_is_refused() {
    let computer = Computer::new();
    let exchange = PrivilegedExchange {
        needed_signature: signature_of_release(&VERSION),
        ..computer.exchange()
    };

    let output = run(exchange);

    computer.assert_old_app_stays(&output);
    assert!(errors_of(&output).contains("failed to satisfy specified code requirement"));
}

#[test]
fn a_correctly_signed_app_of_another_version_is_refused() {
    for wanted_version in [OLDER_VERSION, NEWER_VERSION] {
        let computer = Computer::new();
        let exchange = PrivilegedExchange {
            needed_signature: identity_of_release(&wanted_version),
            ..computer.exchange()
        };

        let output = run(exchange);

        computer.assert_old_app_stays(&output);
        assert!(errors_of(&output).contains("failed to satisfy specified code requirement"));
    }
}

#[test]
fn a_link_to_a_correctly_signed_app_is_refused() {
    let computer = Computer::new();
    let signed_app = computer.folder.path().join("elsewhere.app");
    fs::rename(computer.new_app(), &signed_app).unwrap();
    symlink(&signed_app, computer.new_app()).unwrap();

    computer.assert_old_app_stays(&run(computer.exchange()));
}

#[test]
fn a_missing_new_app_leaves_the_old_one() {
    let computer = Computer::new();
    fs::remove_dir_all(computer.new_app()).unwrap();

    computer.assert_old_app_stays(&run(computer.exchange()));
}

#[test]
fn the_old_app_is_put_back_when_the_new_one_arrives_only_in_part() {
    let computer = Computer::new();
    let stopping_halfway = r#"mv() {
        [ "$1" != "$checked_app" ] && { /bin/mv "$@"; return; }
        mkdir "$2"
        return 1
    }"#;

    computer.assert_old_app_stays(&run_with_stand_in(stopping_halfway, computer.exchange()));
}

#[test]
fn the_old_app_is_put_back_when_another_app_takes_its_place_first() {
    let computer = Computer::new();
    let being_faster = r#"mv() {
        [ "$1" = "$checked_app" ] && mkdir "$2"
        /bin/mv "$@"
    }"#;

    computer.assert_old_app_stays(&run_with_stand_in(being_faster, computer.exchange()));
}

#[test]
fn the_old_app_is_put_back_when_the_exchange_is_stopped() {
    let computer = Computer::new();
    let being_stopped = r#"mv() {
        [ "$1" = "$checked_app" ] && kill -TERM $$
        /bin/mv "$@"
    }"#;

    computer.assert_old_app_stays(&run_with_stand_in(being_stopped, computer.exchange()));
}

#[test]
fn the_old_app_is_put_back_when_the_exchange_is_stopped_while_the_new_one_arrives() {
    let computer = Computer::new();
    let being_stopped_halfway = r#"mv() {
        [ "$1" != "$checked_app" ] && { /bin/mv "$@"; return; }
        mkdir "$2"
        kill -TERM $$
    }"#;

    computer.assert_old_app_stays(&run_with_stand_in(
        being_stopped_halfway,
        computer.exchange(),
    ));
}

fn kept_old_app(output: &Output) -> PathBuf {
    assert!(!output.status.success());
    let message = errors_of(output);
    let old_app = message
        .trim()
        .strip_prefix("The installed app may be missing or damaged. The old version is in ")
        .unwrap();
    old_app.into()
}

#[test]
fn an_old_app_that_can_not_be_put_back_is_kept_and_named() {
    let computer = Computer::new();
    let moving_only_once = r#"mv() {
        [ "$1" = "$installed_app" ] && /bin/mv "$@"
    }"#;

    let output = run_with_stand_in(moving_only_once, computer.exchange());

    assert_eq!(version_of(&kept_old_app(&output)), "old");
}

#[test]
fn the_only_whole_copy_of_the_old_app_is_kept_when_deleting_it_fails_halfway() {
    let computer = Computer::new();
    let copying_and_deleting_halfway = r#"mv() {
        cp -R "$1" "$2"
        rm -rf "$1/Contents/Resources"
        return 1
    }"#;

    let output = run_with_stand_in(copying_and_deleting_halfway, computer.exchange());

    assert_eq!(version_of(&kept_old_app(&output)), "old");
}

#[test]
fn the_installed_app_stays_when_copying_it_fails_halfway() {
    let computer = Computer::new();
    let copying_halfway = r#"mv() {
        mkdir "$2"
        return 1
    }"#;

    let output = run_with_stand_in(copying_halfway, computer.exchange());

    assert!(kept_old_app(&output).exists());
    assert_eq!(computer.installed_version(), "old");
}

#[test]
fn the_system_reads_the_signature_of_every_release_as_it_is_written() {
    for version in ["1.10.0", "1.10.0-beta.1+build-5"] {
        let signature = signature_of_release(&Version::parse(version).unwrap());
        let output = Command::new("/usr/bin/csreq")
            .arg(format!("-r={signature}"))
            .arg("-t")
            .output()
            .unwrap();

        let understood = String::from_utf8(output.stdout).unwrap().to_lowercase();
        assert_eq!(understood.trim(), signature.to_lowercase());
    }
}

#[test]
fn a_text_that_would_change_the_needed_signature_is_no_version() {
    for text in [
        r#"1.10.0" or anchor apple"#,
        "1.10.0 or anchor apple",
        "1.10.0\n",
    ] {
        assert!(Version::parse(text).is_err(), "{text}");
    }
}

#[test]
fn every_argument_reaches_the_shell_unchanged_through_the_script_of_the_system() {
    let computer = Computer::new();
    let script_without_rights = RUN_AS_ADMINISTRATOR.replace(WITH_ADMINISTRATOR_RIGHTS, "");
    assert!(!script_without_rights.contains("administrator"));

    let output = Command::new("/usr/bin/osascript")
        .env_clear()
        .arg("-e")
        .arg(script_without_rights)
        .args(computer.exchange().shell_arguments())
        .output()
        .unwrap();

    assert!(output.status.success(), "{}", errors_of(&output));
    computer.assert_installed_and_cleaned_up("new");
}
