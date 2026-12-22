use std::fs;
use std::path::PathBuf;

use omegaterm_engine::settings::replace_file::replace_file;
use tempfile::TempDir;

struct Folder {
    file: PathBuf,
    files: TempDir,
}

impl Folder {
    fn new() -> Self {
        let files = TempDir::new().unwrap();
        Self {
            file: files.path().join("settings.toml"),
            files,
        }
    }

    fn file_count(&self) -> usize {
        fs::read_dir(self.files.path()).unwrap().count()
    }
}

#[test]
fn a_file_is_created_and_then_replaced_without_leftovers() {
    let folder = Folder::new();

    replace_file(&folder.file, "one").unwrap();
    replace_file(&folder.file, "two").unwrap();

    assert_eq!(fs::read_to_string(&folder.file).unwrap(), "two");
    assert_eq!(folder.file_count(), 1);
}

#[test]
fn a_file_that_someone_has_open_can_be_replaced() {
    let folder = Folder::new();
    fs::write(&folder.file, "one").unwrap();
    let opened = fs::File::open(&folder.file).unwrap();

    replace_file(&folder.file, "two").unwrap();

    assert_eq!(fs::read_to_string(&folder.file).unwrap(), "two");
    drop(opened);
}

#[test]
fn a_failed_replacement_leaves_nothing_behind() {
    let folder = Folder::new();
    fs::create_dir(&folder.file).unwrap();
    fs::write(folder.file.join("inside"), "").unwrap();

    assert!(replace_file(&folder.file, "text").is_err());
    assert_eq!(folder.file_count(), 1);
}

#[test]
fn a_missing_folder_is_reported() {
    let folder = Folder::new();

    assert!(replace_file(&folder.file.join("missing/file"), "text").is_err());
}

#[cfg(unix)]
#[test]
fn a_linked_file_stays_a_link_and_keeps_its_permissions() {
    use std::os::unix::fs::{PermissionsExt, symlink};

    const OWNER_READS_AND_WRITES: u32 = 0o600;
    let folder = Folder::new();
    let real_file = folder.files.path().join("dotfiles.toml");
    fs::write(&real_file, "one").unwrap();
    fs::set_permissions(
        &real_file,
        fs::Permissions::from_mode(OWNER_READS_AND_WRITES),
    )
    .unwrap();
    symlink(&real_file, &folder.file).unwrap();

    replace_file(&folder.file, "two").unwrap();

    let permissions = fs::metadata(&real_file).unwrap().permissions();
    assert!(fs::symlink_metadata(&folder.file).unwrap().is_symlink());
    assert_eq!(fs::read_to_string(&real_file).unwrap(), "two");
    assert_eq!(permissions.mode() & 0o777, OWNER_READS_AND_WRITES);
}
