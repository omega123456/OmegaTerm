use std::path::Path;

use omegaterm_engine::shells::posix_paths::{posix_path, windows_path};

const PATHS: [(&str, &str); 3] = [
    (r"C:\Users\Ome ga\á%", "/c/Users/Ome ga/á%"),
    (r"D:\", "/d/"),
    (r"\\server\share\folder", "//server/share/folder"),
];

#[test]
fn windows_paths_become_posix_paths_and_back() {
    for (windows, posix) in PATHS {
        assert_eq!(posix_path(Path::new(windows)), posix);
        assert_eq!(windows_path(posix), Path::new(windows));
    }
}

#[test]
fn a_drive_with_a_colon_is_understood() {
    assert_eq!(windows_path("/C:/Users"), Path::new(r"C:\Users"));
    assert_eq!(windows_path("/c"), Path::new(r"C:\"));
}

#[test]
fn a_posix_path_stays_as_it_is() {
    assert_eq!(posix_path(Path::new("/usr/a:b")), "/usr/a:b");
}
