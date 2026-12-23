use std::path::{Path, PathBuf};

use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::shells::remote::linux_folder::{WantedFolder, linux_folder};
use tempfile::TempDir;

const HOME: &str = "/people/me";

fn linux_text(folder: &str) -> Option<String> {
    linux_folder(Path::new(folder)).map(|folder| folder.to_string_lossy().into_owned())
}

fn start_folder(shell: &ShellId, folder: &Path) -> PathBuf {
    WantedFolder {
        shell,
        folder,
        otherwise: Path::new(HOME),
    }
    .start_folder()
}

fn ubuntu() -> ShellId {
    ShellId::Wsl("Ubuntu".into())
}

#[test]
fn a_saved_linux_folder_is_written_the_linux_way() {
    for saved in ["/home/me/api", r"\home\me\api"] {
        assert_eq!(linux_text(saved).as_deref(), Some("/home/me/api"));
    }
    for root in ["/", r"\"] {
        assert_eq!(linux_text(root).as_deref(), Some("/"));
    }
    assert_eq!(linux_text("/home/me/a:b").as_deref(), Some("/home/me/a:b"));
}

#[test]
fn a_windows_folder_is_no_linux_folder() {
    let windows_folders = [r"C:\Users\me\api", "c:/Users/me", r"\\server\share", ""];
    for saved in windows_folders {
        assert_eq!(linux_text(saved), None, "{saved}");
    }
}

#[test]
fn a_linux_shell_starts_in_its_folder_although_this_computer_lacks_it() {
    let folder = start_folder(&ubuntu(), Path::new(r"\home\me\api"));
    assert_eq!(folder.to_string_lossy(), "/home/me/api");
}

#[test]
fn a_missing_folder_of_this_computer_is_replaced() {
    let missing = Path::new(r"C:\missing\folder");
    assert_eq!(start_folder(&ubuntu(), missing), Path::new(HOME));
    let missing = Path::new("/missing/folder");
    assert_eq!(start_folder(&ShellId::GitBash, missing), Path::new(HOME));
}

#[test]
fn an_existing_folder_of_this_computer_stays_as_it_is() {
    let existing = TempDir::new().unwrap();
    assert_eq!(
        start_folder(&ShellId::GitBash, existing.path()),
        existing.path()
    );
    #[cfg(windows)]
    assert_eq!(start_folder(&ubuntu(), existing.path()), existing.path());
}
