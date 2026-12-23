use std::fs;
use std::path::{Path, PathBuf};

pub struct ReadOnlyFile {
    file: PathBuf,
    permissions_before: fs::Permissions,
}

impl ReadOnlyFile {
    pub fn protect(file: &Path) -> Self {
        let permissions_before = fs::metadata(file).unwrap().permissions();
        let mut permissions = permissions_before.clone();
        permissions.set_readonly(true);
        fs::set_permissions(file, permissions).unwrap();
        Self {
            file: file.into(),
            permissions_before,
        }
    }
}

impl Drop for ReadOnlyFile {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.file, self.permissions_before.clone());
    }
}
