use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

const NEW_FILE_PREFIX: &str = ".omegaterm-";
const NEW_FILE_SUFFIX: &str = ".new";
const RETRIES_WHILE_FILE_IS_BUSY: usize = 10;
const PAUSE_BETWEEN_RETRIES: Duration = Duration::from_millis(25);

pub fn replace_file(file: &Path, text: &str) -> io::Result<()> {
    let target = real_file(file);
    let folder = target.parent().unwrap_or_else(|| Path::new(""));
    let mut new_file = tempfile::Builder::new()
        .prefix(NEW_FILE_PREFIX)
        .suffix(NEW_FILE_SUFFIX)
        .make_in(folder, |path| File::create_new(path))?;
    new_file.write_all(text.as_bytes())?;
    new_file.as_file().sync_all()?;
    if let Ok(existing) = fs::metadata(&target) {
        new_file.as_file().set_permissions(existing.permissions())?;
    }
    move_file(&new_file.into_temp_path(), &target)
}

pub fn move_file(from: &Path, to: &Path) -> io::Result<()> {
    for _ in 0..RETRIES_WHILE_FILE_IS_BUSY {
        if fs::rename(from, to).is_ok() {
            return Ok(());
        }
        thread::sleep(PAUSE_BETWEEN_RETRIES);
    }
    fs::rename(from, to)
}

pub fn real_file(file: &Path) -> PathBuf {
    fs::canonicalize(file).unwrap_or_else(|_| file.into())
}
