use std::fs;
use std::path::PathBuf;

use gpui::TestAppContext;
use omegaterm_app::application::link_opening::LinkOpening;
use omegaterm_engine::contract::snapshot::LinkTarget;
use tempfile::TempDir;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

struct Files(TempDir);

impl Files {
    fn new() -> Self {
        Self(TempDir::new().unwrap())
    }

    fn file(&self, name: &str) -> PathBuf {
        let path = self.0.path().join(name);
        fs::write(&path, "contents").unwrap();
        path
    }

    fn folder(&self, name: &str) -> PathBuf {
        let path = self.0.path().join(name);
        fs::create_dir_all(&path).unwrap();
        path
    }
}

fn opening_of(path: PathBuf) -> LinkOpening {
    LinkOpening::of(&LinkTarget::File {
        path,
        position: None,
    })
}

fn assert_opens(path: PathBuf) {
    assert_eq!(opening_of(path.clone()), LinkOpening::OpenFile(path));
}

fn assert_is_shown_in_its_folder(path: PathBuf) {
    assert_eq!(opening_of(path.clone()), LinkOpening::ShowInFolder(path));
}

#[test]
fn documents_source_files_and_folders_open() {
    let files = Files::new();
    for name in [
        "report.PDF",
        "notes.md",
        "main.rs",
        "table.csv",
        "picture.png",
        "archive.zip",
        "LICENSE",
        ".gitignore",
    ] {
        assert_opens(files.file(name));
    }
    assert_opens(files.folder("project"));
    assert_opens(files.folder("my.project"));
}

#[test]
fn everything_that_could_run_is_shown_in_its_folder() {
    let files = Files::new();
    for name in [
        "setup.exe",
        "SETUP.EXE",
        "tool.com",
        "run.bat",
        "run.cmd",
        "run.ps1",
        "macro.vbs",
        "page.hta",
        "install.msi",
        "saver.scr",
        "library.jar",
        "shortcut.lnk",
        "address.url",
        "place.webloc",
        "place.fileloc",
        "do.command",
        "do.tool",
        "window.terminal",
        "run.sh",
        "run.py",
        "script.scpt",
        "book.xlsm",
        "disk.dmg",
        "package.pkg",
        "unknown.kind",
    ] {
        assert_is_shown_in_its_folder(files.file(name));
    }
}

#[test]
fn a_file_that_has_gone_is_shown_in_its_folder() {
    let files = Files::new();
    assert_is_shown_in_its_folder(files.0.path().join("gone.txt"));
}

#[test]
fn javascript_opens_only_where_the_system_does_not_run_it() {
    let files = Files::new();
    let path = files.file("index.js");
    let expected = match cfg!(windows) {
        true => LinkOpening::ShowInFolder(path.clone()),
        false => LinkOpening::OpenFile(path.clone()),
    };

    assert_eq!(opening_of(path), expected);
}

#[gpui::test]
fn a_chosen_link_reaches_the_system_with_the_safe_way_to_open_it(cx: &mut TestAppContext) {
    let files = Files::new();
    let script = files.file("run.command");
    let address = "https://example.com/docs".to_owned();
    let mut window = WindowTester::open(SampleSetup::default(), cx);

    window.change(|application, cx| {
        let target = LinkTarget::File {
            path: script.clone(),
            position: None,
        };
        application.open_link(&target, cx);
        application.open_link(&LinkTarget::Address(address.clone()), cx);
    });

    assert_eq!(
        window.system.opened_links(),
        [
            LinkOpening::ShowInFolder(script),
            LinkOpening::OpenAddress(address)
        ]
    );
}

#[cfg(unix)]
mod on_the_mac {
    use std::os::unix::fs::{PermissionsExt as _, symlink};

    use super::*;

    const EXECUTABLE: u32 = 0o755;

    #[test]
    fn files_with_the_permission_to_run_are_shown_whatever_their_name() {
        let files = Files::new();
        for name in ["program", "notes.txt"] {
            let path = files.file(name);
            fs::set_permissions(&path, fs::Permissions::from_mode(EXECUTABLE)).unwrap();
            assert_is_shown_in_its_folder(path);
        }
    }

    #[test]
    fn app_bundles_are_shown_even_when_their_name_hides_it() {
        let files = Files::new();
        assert_is_shown_in_its_folder(files.folder("Tool.app"));
        assert_is_shown_in_its_folder(files.folder("Task.Workflow"));
        files.folder("odd-name/Contents/MacOS");
        assert_is_shown_in_its_folder(files.0.path().join("odd-name"));
    }

    #[test]
    fn a_link_counts_as_what_it_points_to() {
        let files = Files::new();
        let app = files.folder("Tool.app");
        let link_to_app = files.0.path().join("a folder");
        symlink(app, &link_to_app).unwrap();
        assert_is_shown_in_its_folder(link_to_app);

        let script = files.file("run.command");
        let link_to_script = files.0.path().join("notes.txt");
        symlink(script, &link_to_script).unwrap();
        assert_is_shown_in_its_folder(link_to_script);
    }

    #[test]
    fn an_alias_made_by_the_finder_is_shown() {
        let files = Files::new();
        let alias = files.0.path().join("notes.txt");
        fs::write(&alias, b"book\0\0\0\0mark and more").unwrap();
        assert_is_shown_in_its_folder(alias);
    }
}
