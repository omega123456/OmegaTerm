use std::fs::{self, File, Metadata};
use std::io::Read as _;
use std::path::{Component, Path, PathBuf};

use crate::contract::project_commands::UnavailableReason;
use crate::contract::shells::Platform;

const SLASHES: [char; 2] = ['\\', '/'];
const SYSTEM_PREFIX: &str = "??";
const EXTENDED_UNC_PREFIX: &str = "\\\\?\\UNC\\";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BoundedReadError {
    TooLarge,
    InvalidUtf8,
    Unreadable,
}

pub fn check_local_folder(path: &Path, platform: Platform) -> Result<PathBuf, UnavailableReason> {
    if !is_lexically_local(path, platform) {
        return Err(UnavailableReason::NetworkLocation);
    }
    if !is_on_local_volume(path, platform) {
        return Err(UnavailableReason::NetworkLocation);
    }
    let metadata = fs::symlink_metadata(path).map_err(|_| UnavailableReason::NoLocalFolder)?;
    if is_link_or_junction(&metadata) || !metadata.is_dir() {
        return Err(UnavailableReason::NoLocalFolder);
    }
    let canonical = path
        .canonicalize()
        .map_err(|_| UnavailableReason::NoLocalFolder)?;
    if !is_lexically_local(&canonical, platform) || !is_on_local_volume(&canonical, platform) {
        return Err(UnavailableReason::NetworkLocation);
    }
    Ok(canonical)
}

pub fn is_lexically_local(path: &Path, platform: Platform) -> bool {
    let text = path.to_string_lossy();
    if starts_with_two_slashes(&text) || is_system_namespace(&text) {
        return false;
    }
    match platform {
        Platform::Windows => !is_windows_unc_or_device(&text),
        Platform::Mac => true,
    }
}

fn starts_with_two_slashes(text: &str) -> bool {
    let is_extended_drive = text.starts_with("\\\\?\\")
        && !text
            .to_ascii_uppercase()
            .starts_with(&EXTENDED_UNC_PREFIX.to_ascii_uppercase());
    if is_extended_drive {
        return false;
    }
    text.strip_prefix(SLASHES)
        .and_then(|rest| rest.strip_prefix(SLASHES))
        .is_some()
}

fn is_system_namespace(text: &str) -> bool {
    text.strip_prefix(SLASHES)
        .is_some_and(|rest| rest.starts_with(SYSTEM_PREFIX))
}

fn is_windows_unc_or_device(text: &str) -> bool {
    let upper = text.to_ascii_uppercase();
    upper.starts_with(&EXTENDED_UNC_PREFIX.to_ascii_uppercase())
        || text.starts_with("\\\\.\\")
        || text.starts_with("//./")
}

fn is_on_local_volume(path: &Path, platform: Platform) -> bool {
    if platform != Platform::current() {
        return true;
    }
    os_volume_is_local(path)
}

#[cfg(target_os = "macos")]
fn os_volume_is_local(path: &Path) -> bool {
    use std::ffi::{CStr, CString};
    use std::os::unix::ffi::OsStrExt as _;

    const NETWORK_FS_TYPES: [&str; 8] = [
        "smbfs", "nfs", "afpfs", "webdav", "cifs", "sshfs", "osxfuse", "macfuse",
    ];

    let Ok(cstring) = CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    let mut stats = std::mem::MaybeUninit::<libc::statfs>::zeroed();
    let result = unsafe { libc::statfs(cstring.as_ptr(), stats.as_mut_ptr()) };
    if result != 0 {
        return false;
    }
    let stats = unsafe { stats.assume_init() };
    let local_flag = u32::try_from(libc::MNT_LOCAL).unwrap_or_default();
    if (stats.f_flags & local_flag) == 0 {
        return false;
    }
    let fs_type = unsafe { CStr::from_ptr(stats.f_fstypename.as_ptr()) };
    let name = fs_type.to_string_lossy().to_ascii_lowercase();
    !NETWORK_FS_TYPES.contains(&name.as_str())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn os_volume_is_local(_path: &Path) -> bool {
    true
}

#[cfg(windows)]
fn os_volume_is_local(path: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt as _;
    use windows::Win32::Storage::FileSystem::GetDriveTypeW;
    use windows::core::PCWSTR;

    const DRIVE_REMOVABLE: u32 = 2;
    const DRIVE_FIXED: u32 = 3;
    const DRIVE_RAMDISK: u32 = 6;

    let Some(root) = windows_drive_root(path) else {
        return false;
    };
    let wide: Vec<u16> = root
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let drive_type = unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) };
    matches!(drive_type, DRIVE_FIXED | DRIVE_REMOVABLE | DRIVE_RAMDISK)
}

#[cfg(windows)]
fn windows_drive_root(path: &Path) -> Option<PathBuf> {
    let mut components = path.components();
    let Component::Prefix(prefix) = components.next()? else {
        return None;
    };
    let mut root = PathBuf::from(prefix.as_os_str());
    root.push("\\");
    Some(root)
}

pub fn is_link_or_junction(metadata: &Metadata) -> bool {
    metadata.file_type().is_symlink() || is_windows_reparse_point(metadata)
}

#[cfg(windows)]
fn is_windows_reparse_point(metadata: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt as _;

    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
    (metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0
}

#[cfg(not(windows))]
const fn is_windows_reparse_point(_metadata: &Metadata) -> bool {
    false
}

pub fn safe_regular_file(path: &Path, boundary: &Path) -> Option<PathBuf> {
    let metadata = fs::symlink_metadata(path).ok()?;
    if is_link_or_junction(&metadata) || !metadata.file_type().is_file() {
        return None;
    }
    if !has_no_linked_ancestors(path, boundary) {
        return None;
    }
    let canonical = path.canonicalize().ok()?;
    canonical.starts_with(boundary).then_some(canonical)
}

pub fn safe_directory(path: &Path, boundary: &Path) -> Option<PathBuf> {
    let metadata = fs::symlink_metadata(path).ok()?;
    if is_link_or_junction(&metadata) || !metadata.file_type().is_dir() {
        return None;
    }
    if !has_no_linked_ancestors(path, boundary) {
        return None;
    }
    let canonical = path.canonicalize().ok()?;
    canonical.starts_with(boundary).then_some(canonical)
}

fn has_no_linked_ancestors(path: &Path, boundary: &Path) -> bool {
    let Ok(relative) = path.strip_prefix(boundary) else {
        return false;
    };
    let mut current = boundary.to_path_buf();
    for component in relative.components() {
        let Component::Normal(segment) = component else {
            return false;
        };
        current.push(segment);
        let Ok(metadata) = fs::symlink_metadata(&current) else {
            return false;
        };
        if is_link_or_junction(&metadata) {
            return false;
        }
    }
    true
}

pub fn read_bounded_file(path: &Path, max_bytes: u64) -> Result<String, BoundedReadError> {
    let file = File::open(path).map_err(|_| BoundedReadError::Unreadable)?;
    let mut buffer = Vec::new();
    let limit = max_bytes.saturating_add(1);
    file.take(limit)
        .read_to_end(&mut buffer)
        .map_err(|_| BoundedReadError::Unreadable)?;
    if u64::try_from(buffer.len()).unwrap_or(u64::MAX) > max_bytes {
        return Err(BoundedReadError::TooLarge);
    }
    String::from_utf8(buffer).map_err(|_| BoundedReadError::InvalidUtf8)
}

pub fn is_home_cargo_folder(folder: &Path, home: &Path) -> bool {
    if folder == home {
        return true;
    }
    let (Ok(folder), Ok(home)) = (folder.canonicalize(), home.canonicalize()) else {
        return false;
    };
    folder == home
}
