use omegaterm_engine::command_line::session::search_path::SearchPath;
use tempfile::TempDir;

use crate::scripts_to_run::write_program;
fn folders_told_by_fish(script: &str) -> Option<String> {
    let files = TempDir::new().unwrap();
    let fish = files.path().join("fish");
    write_program(&fish, &format!("#!/bin/sh\n{script}\n"));
    let folders = SearchPath::AskFish(fish).find();
    folders.map(|folders| folders.into_string().unwrap())
}

#[test]
fn a_known_search_path_is_used_as_it_is() {
    let known = SearchPath::Known("/one:/two".into());
    assert_eq!(known.find(), Some("/one:/two".into()));
    assert_eq!(SearchPath::SameAsThisApp.find(), None);
}

#[test]
fn fish_is_asked_for_its_own_search_path() {
    let folders = folders_told_by_fish("echo /one:/two");
    assert_eq!(folders.as_deref(), Some("/one:/two"));
}

#[test]
fn a_fish_that_says_nothing_gives_no_search_path() {
    assert_eq!(folders_told_by_fish("exit 1"), None);
    assert_eq!(SearchPath::AskFish("/missing/fish".into()).find(), None);
}
