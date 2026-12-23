use std::thread;

use futures::StreamExt as _;
use futures::executor::block_on;
use omegaterm_app::application::single_copy::{
    RunningCopy, Start, claim, keep_other_copies_closed,
};
use omegaterm_engine::folders::PersonalFolders;
use tempfile::TempDir;

fn only_copy(folders: &PersonalFolders) -> RunningCopy {
    let Start::OnlyCopy(copy) = claim(folders).unwrap() else {
        panic!("another copy is open");
    };
    *copy
}

#[test]
fn a_second_start_calls_the_first_copy_and_ends() {
    let home = TempDir::new().unwrap();
    let folders = PersonalFolders::in_home(home.path());
    folders.create().unwrap();
    let mut first_copy = only_copy(&folders);

    let second_start = claim(&folders).unwrap();

    assert!(matches!(second_start, Start::AnotherCopyIsOpen));
    assert_eq!(block_on(first_copy.calls.next()), Some(()));
}

#[test]
fn the_app_starts_again_after_it_ended() {
    let home = TempDir::new().unwrap();
    let folders = PersonalFolders::in_home(home.path());
    folders.create().unwrap();
    drop(only_copy(&folders));

    drop(only_copy(&folders));
}

#[test]
fn the_update_helper_keeps_the_app_closed_after_the_open_copy_ended() {
    let home = TempDir::new().unwrap();
    let folders = PersonalFolders::in_home(home.path());
    folders.create().unwrap();
    let open_copy = only_copy(&folders);
    let waiting = {
        let folders = folders.clone();
        thread::spawn(move || keep_other_copies_closed(&folders).unwrap())
    };
    drop(open_copy);

    let lock = waiting.join().unwrap();

    assert!(matches!(claim(&folders).unwrap(), Start::AnotherCopyIsOpen));
    drop(lock);
    drop(only_copy(&folders));
}
