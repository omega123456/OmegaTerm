use std::path::Path;

use omegaterm_engine::contract::shells::Platform;
use omegaterm_engine::terminal::network_paths::PathFromOutput;

const NETWORK_PATHS: [&str; 16] = [
    r"\\host\share\file.txt",
    r"\\host\share",
    r"\\host",
    r"\\",
    "//host/share/file.txt",
    r"\/host\share/file.txt",
    r"/\host/share\file.txt",
    r"\\\host\share\file.txt",
    r"\\127.0.0.1\C$\file.txt",
    r"\\?\UNC\host\share\file.txt",
    r"\\?\C:\work\file.txt",
    "//?/UNC/host/share/file.txt",
    r"\\.\UNC\host\share\file.txt",
    r"\\.\pipe\name",
    r"\??\UNC\host\share\file.txt",
    "/??/UNC/host/share/file.txt",
];

fn is_looked_up_on_windows(path: &str, current_folder: &str) -> bool {
    let from_output = PathFromOutput {
        path: Path::new(path),
        current_folder: Some(Path::new(current_folder)),
    };
    from_output.may_be_looked_up(Platform::Windows)
}

#[test]
fn network_paths_are_not_looked_up_on_windows() {
    for path in NETWORK_PATHS {
        assert!(!is_looked_up_on_windows(path, r"C:\work"), "for {path}");
        let without_folder = PathFromOutput {
            path: Path::new(path),
            current_folder: None,
        };
        assert!(
            !without_folder.may_be_looked_up(Platform::Windows),
            "for {path}"
        );
    }
}

#[test]
fn paths_on_this_computer_are_looked_up_on_windows() {
    for path in [
        r"C:\work\file.txt",
        "C:/work/file.txt",
        r"C:\\work\\file.txt",
        r"\work\file.txt",
        "/work/file.txt",
        "file.txt",
    ] {
        assert!(is_looked_up_on_windows(path, r"C:\work"), "for {path}");
    }
}

#[test]
fn paths_on_the_share_of_the_current_folder_are_looked_up_on_windows() {
    for (path, current_folder) in [
        (r"\\host\share\file.txt", r"\\host\share"),
        (r"\\host\share\other\file.txt", r"\\host\share\work"),
        ("//HOST/Share/file.txt", r"\\host\share\work"),
        (
            r"\\wsl.localhost\Ubuntu\etc\hosts",
            r"\\wsl.localhost\Ubuntu\home\me",
        ),
        (r"\\wsl$\Ubuntu\home\me\file.txt", r"\\wsl$\Ubuntu\home\me"),
        (
            "//wsl.localhost/Ubuntu/home/me/file.txt",
            "//wsl.localhost/Ubuntu/home/me",
        ),
    ] {
        assert!(is_looked_up_on_windows(path, current_folder), "for {path}");
    }
}

#[test]
fn a_network_folder_does_not_allow_other_shares() {
    for (path, current_folder) in [
        (r"\\other\share\file.txt", r"\\host\share"),
        (r"\\host\other\file.txt", r"\\host\share"),
        (r"\\host\shared\file.txt", r"\\host\share"),
        (r"\\host", r"\\host\share"),
        (r"\\host\\evil", r"\\host\\share"),
        (r"\\?\UNC\evil\share\file.txt", r"\\?\UNC\host\share"),
        (r"\\.\UNC\evil\share\file.txt", r"\\.\UNC\host\share"),
        (r"\??\UNC\host\share\file.txt", r"\\host\share"),
        (r"\\wsl.localhost\Other\file", r"\\wsl.localhost\Ubuntu"),
    ] {
        assert!(!is_looked_up_on_windows(path, current_folder), "for {path}");
    }
}

#[test]
fn two_slashes_mean_nothing_special_on_the_mac() {
    for path in NETWORK_PATHS {
        let from_output = PathFromOutput {
            path: Path::new(path),
            current_folder: None,
        };
        assert!(from_output.may_be_looked_up(Platform::Mac), "for {path}");
    }
}
