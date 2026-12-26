use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use alacritty_terminal::index::{Column, Line, Point};
use omegaterm_engine::contract::colours::ColourPalette;
use omegaterm_engine::contract::snapshot::{LinkTarget, PaneSize};
use omegaterm_engine::terminal::emulator::{Emulator, EmulatorSetup};
use omegaterm_engine::terminal::links::{self, LinkFolders, OutputOrigin};
use tempfile::TempDir;

const FILE_NAME: &str = "notes.txt";

struct FolderWithFile {
    folder: TempDir,
}

impl FolderWithFile {
    fn create() -> Self {
        let folder = TempDir::new().unwrap();
        fs::write(folder.path().join(FILE_NAME), "").unwrap();
        Self { folder }
    }

    fn path(&self) -> &Path {
        self.folder.path()
    }
}

fn link_at_the_end_of(text: &str, folders: LinkFolders) -> Option<LinkTarget> {
    let mut emulator = Emulator::new(EmulatorSetup {
        size: PaneSize {
            columns: 200,
            rows: 5,
        },
        scrollback_lines: 50,
        palette: Arc::new(ColourPalette::default()),
    });
    emulator.show(text.as_bytes());
    let last_character = Point::new(Line(0), Column(text.len() - 1));
    let origin = OutputOrigin::ThisComputer(folders);
    links::find(&emulator, last_character, &origin).map(|link| link.target)
}

const fn file(path: PathBuf) -> LinkTarget {
    LinkTarget::File {
        path,
        position: None,
    }
}

#[test]
fn a_file_in_the_current_folder_is_a_link() {
    let place = FolderWithFile::create();
    let folders = LinkFolders {
        current: Some(place.path().into()),
        home: place.path().into(),
    };
    let found = link_at_the_end_of(FILE_NAME, folders);
    assert_eq!(found, Some(file(place.path().join(FILE_NAME))));
}

#[cfg(unix)]
#[test]
fn a_path_that_begins_with_two_slashes_is_a_link_on_the_mac() {
    let place = FolderWithFile::create();
    let path = format!("/{}/{FILE_NAME}", place.path().display());
    let folders = LinkFolders {
        current: None,
        home: place.path().into(),
    };
    let found = link_at_the_end_of(&path, folders);
    assert_eq!(found, Some(file(path.into())));
}

#[cfg(windows)]
mod on_windows {
    use super::{FILE_NAME, FolderWithFile, file, link_at_the_end_of};
    use omegaterm_engine::terminal::links::LinkFolders;
    use std::path::{Path, PathBuf};

    fn through_the_network(folder: &Path) -> PathBuf {
        let path = folder.display().to_string().replacen(':', "$", 1);
        format!(r"\\localhost\{path}").into()
    }

    #[test]
    fn existing_files_on_a_network_share_are_no_links() {
        let place = FolderWithFile::create();
        let share = through_the_network(place.path());
        let with_backslashes = share.join(FILE_NAME).display().to_string();
        let with_slashes = with_backslashes.replace('\\', "/");
        for text in [
            with_backslashes.clone(),
            format!("{with_backslashes}:12:3"),
            with_slashes.clone(),
            format!("file:{with_slashes}"),
            format!("file://{with_slashes}"),
            format!("~/{with_slashes}"),
        ] {
            let folders = LinkFolders {
                current: Some(place.path().into()),
                home: place.path().into(),
            };
            assert_eq!(link_at_the_end_of(&text, folders), None, "for {text}");
        }
    }

    #[test]
    fn files_on_the_share_of_the_current_folder_stay_links() {
        let place = FolderWithFile::create();
        let share = through_the_network(place.path());
        let network_file = share.join(FILE_NAME);
        let expected = network_file.exists().then(|| file(network_file.clone()));
        for text in [FILE_NAME.into(), network_file.display().to_string()] {
            let folders = LinkFolders {
                current: Some(share.clone()),
                home: place.path().into(),
            };
            assert_eq!(link_at_the_end_of(&text, folders), expected, "for {text}");
        }
    }
}
