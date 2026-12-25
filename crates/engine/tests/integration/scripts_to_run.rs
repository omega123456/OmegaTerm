use std::fs::{self, Permissions};
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::io::{ErrorKind, Write as _};
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use tempfile::NamedTempFile;

const FOLDER_OF_KEPT_SCRIPTS: &str = "scripts-to-run";
const ONLY_READ_AND_RUN: u32 = 0o500;

// macOS scans every new program for about 200 ms before its first start, one program at a time.
pub fn write_program(path: &Path, script: &str) {
    remove_earlier_program(path);
    fs::hard_link(kept_script(script), path).unwrap();
}

fn remove_earlier_program(path: &Path) {
    if path.exists() {
        fs::remove_file(path).unwrap();
    }
}

fn kept_script(script: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(FOLDER_OF_KEPT_SCRIPTS);
    let kept = folder.join(name_of(script));
    if !kept.exists() {
        fs::create_dir_all(&folder).unwrap();
        keep(script, &kept);
    }
    kept
}

fn name_of(script: &str) -> String {
    let mut hasher = DefaultHasher::new();
    script.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn keep(script: &str, kept: &Path) {
    let mut file = NamedTempFile::new_in(kept.parent().unwrap()).unwrap();
    file.write_all(script.as_bytes()).unwrap();
    fs::set_permissions(file.path(), Permissions::from_mode(ONLY_READ_AND_RUN)).unwrap();
    let Err(refused) = file.persist_noclobber(kept) else {
        return;
    };
    assert_eq!(refused.error.kind(), ErrorKind::AlreadyExists);
}
