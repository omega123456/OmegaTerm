use std::fs;
use std::path::{Path, PathBuf};

use omegaterm_engine::contract::shells::{Platform, ShellId};
use omegaterm_engine::shells::catalogue::PlacesToLook;
use tempfile::TempDir;

fn add_program(root: &Path, place: &str) -> PathBuf {
    let program = root.join(place);
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    fs::write(&program, "").unwrap();
    program
}

fn found(places: &PlacesToLook, platform: Platform) -> Vec<ShellId> {
    places
        .shells(platform)
        .into_iter()
        .map(|shell| shell.id)
        .collect()
}

#[test]
fn mac_shells_come_from_the_first_folder_that_has_them() {
    let files = TempDir::new().unwrap();
    let newer_bash = add_program(files.path(), "newer/bash");
    add_program(files.path(), "usual/bash");
    add_program(files.path(), "usual/zsh");
    let places = PlacesToLook {
        program_folders: vec![files.path().join("newer"), files.path().join("usual")],
        ..PlacesToLook::default()
    };
    assert_eq!(found(&places, Platform::Mac), [ShellId::Zsh, ShellId::Bash]);
    assert_eq!(places.find(&ShellId::Bash).unwrap().program, newer_bash);
    assert_eq!(places.find(&ShellId::Fish), None);
}

#[test]
fn every_installed_windows_shell_is_found() {
    let files = TempDir::new().unwrap();
    let windows = files.path().join("Windows");
    for place in [
        "System32/WindowsPowerShell/v1.0/powershell.exe",
        "System32/cmd.exe",
        "System32/wsl.exe",
    ] {
        add_program(&windows, place);
    }
    let programs = files.path().join("Program Files");
    add_program(&programs, "PowerShell/7/pwsh.exe");
    add_program(&programs, "Git/bin/bash.exe");
    let places = PlacesToLook {
        windows_folder: windows,
        installed_programs: vec![programs],
        linux_distributions: vec!["Ubuntu".into()],
        ..PlacesToLook::default()
    };
    assert_eq!(
        found(&places, Platform::Windows),
        [
            ShellId::PowerShell,
            ShellId::PowerShell7,
            ShellId::Cmd,
            ShellId::GitBash,
            ShellId::Wsl("Ubuntu".into()),
        ]
    );
}

#[test]
fn shells_beside_known_programs_are_found() {
    let files = TempDir::new().unwrap();
    add_program(files.path(), "store/pwsh.exe");
    add_program(files.path(), "git/cmd/git.exe");
    let bash = add_program(files.path(), "git/bin/bash.exe");
    let places = PlacesToLook {
        program_folders: vec![files.path().join("store"), files.path().join("git/cmd")],
        linux_distributions: vec!["Ubuntu".into()],
        ..PlacesToLook::default()
    };
    assert_eq!(
        found(&places, Platform::Windows),
        [ShellId::PowerShell7, ShellId::GitBash]
    );
    assert_eq!(places.find(&ShellId::GitBash).unwrap().program, bash);
}
