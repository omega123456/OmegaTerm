use std::fs;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::{Sender, bounded, never};
use omegaterm_engine::command_line::session::search_path::SearchPath;
use omegaterm_engine::folders::PersonalFolders;
use omegaterm_engine::logging;
use tempfile::TempDir;

use crate::engine::privacy::text_of_files_in;
use crate::running_programs::is_running;
use crate::scripts_to_run::write_program;

const LONG: Duration = Duration::from_secs(5);
const SHORT: Duration = Duration::from_secs(1);
const TIME_BETWEEN_LOOKS: Duration = Duration::from_millis(1);
const SCANNED: &str = "scanned";
const STARTED: &str = "started";
const FISH_THAT_NEVER_ENDS: &str = "[ -e \"$HOME/scanned\" ] || exit
sleep 60 &
echo $$ $! > \"$HOME/new\"
mv \"$HOME/new\" \"$HOME/started\"
echo /one:/two
wait";
const FISH_WHOSE_CHILD_KEEPS_THE_OUTPUT_OPEN: &str = "[ -e \"$HOME/scanned\" ] || exit
sleep 60 &
echo $$ $! > \"$HOME/started\"
echo /one:/two";
const FISH_THAT_SAYS_TOO_MUCH: &str = "head -c 2000000 /dev/zero | tr '\\0' 'a'";

fn fish_in(home: &Path, script: &str) -> SearchPath {
    let program = home.join("fish");
    write_program(&program, &format!("#!/bin/sh\n{script}\n"));
    SearchPath::AskFish {
        program,
        home: home.into(),
    }
}

fn fish_that_the_system_has_scanned(home: &Path, script: &str) -> SearchPath {
    let fish = fish_in(home, script);
    assert_eq!(fish.clone().find(LONG, &never()), None);
    fs::write(home.join(SCANNED), "").unwrap();
    fish
}

fn folders_told_by_fish(script: &str) -> Option<String> {
    let home = TempDir::new().unwrap();
    let folders = fish_in(home.path(), script).find(LONG, &never());
    folders.map(|folders| folders.into_string().unwrap())
}

fn assert_that_started_programs_are_gone(home: &Path) {
    let programs = fs::read_to_string(home.join(STARTED)).unwrap();
    assert_eq!(programs.split_whitespace().count(), 2);
    assert!(!programs.split_whitespace().any(is_running));
}

fn assert_that_fish_is_stopped_after_the_time_limit(script: &str) {
    let home = TempDir::new().unwrap();
    let fish = fish_that_the_system_has_scanned(home.path(), script);
    let personal = PersonalFolders::in_home(home.path());
    let running_log = logging::start(&personal).unwrap();
    let started = Instant::now();

    let folders = fish.find(SHORT, &never());

    assert!(started.elapsed() < LONG);
    assert_eq!(folders, None);
    assert_that_started_programs_are_gone(home.path());
    log::logger().flush();
    drop(running_log);
    let log = text_of_files_in(&personal.logs());
    assert_eq!(log.matches("fish did not tell its search path").count(), 1);
    assert!(!log.contains("/one"));
}

#[test]
fn a_known_search_path_is_used_as_it_is() {
    let known = SearchPath::Known("/one:/two".into());
    assert_eq!(known.find(LONG, &never()), Some("/one:/two".into()));
    assert_eq!(SearchPath::SameAsThisApp.find(LONG, &never()), None);
}

#[test]
fn fish_is_asked_for_its_own_search_path() {
    let folders = folders_told_by_fish("echo /one:/two");
    assert_eq!(folders.as_deref(), Some("/one:/two"));
}

#[test]
fn a_fish_that_says_nothing_gives_no_search_path() {
    let missing = SearchPath::AskFish {
        program: "/missing/fish".into(),
        home: "/missing".into(),
    };
    assert_eq!(folders_told_by_fish("exit 1"), None);
    assert_eq!(missing.find(LONG, &never()), None);
}

#[test]
fn a_fish_that_says_too_much_gives_no_search_path() {
    assert!(folders_told_by_fish(FISH_THAT_SAYS_TOO_MUCH).is_none());
}

#[test]
fn a_fish_that_never_ends_is_stopped_with_its_child_after_the_time_limit() {
    assert_that_fish_is_stopped_after_the_time_limit(FISH_THAT_NEVER_ENDS);
}

#[test]
fn a_child_that_keeps_the_output_of_an_ended_fish_open_is_stopped_after_the_time_limit() {
    assert_that_fish_is_stopped_after_the_time_limit(FISH_WHOSE_CHILD_KEEPS_THE_OUTPUT_OPEN);
}

#[test]
fn a_stop_ends_the_question_and_the_programs_of_fish_at_once() {
    let home = TempDir::new().unwrap();
    let fish = fish_that_the_system_has_scanned(home.path(), FISH_THAT_NEVER_ENDS);
    let (stops_when_dropped, stop): (Sender<()>, _) = bounded(1);
    let question = thread::spawn(move || fish.find(LONG, &stop));
    while !home.path().join(STARTED).exists() && !question.is_finished() {
        thread::sleep(TIME_BETWEEN_LOOKS);
    }

    let stopped = Instant::now();
    drop(stops_when_dropped);

    assert_eq!(question.join().unwrap(), None);
    assert!(stopped.elapsed() < SHORT);
    assert_that_started_programs_are_gone(home.path());
}

#[test]
fn fish_is_not_asked_after_a_stop() {
    let home = TempDir::new().unwrap();
    let (stops_when_dropped, stop): (Sender<()>, _) = bounded(1);
    drop(stops_when_dropped);

    let folders = fish_in(home.path(), "echo /one:/two; touch \"$HOME/started\"").find(LONG, &stop);

    assert_eq!(folders, None);
    assert!(!home.path().join(STARTED).exists());
}
