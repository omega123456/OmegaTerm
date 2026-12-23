use std::fs;
use std::path::Path;

use gpui::TestAppContext;
use tempfile::TempDir;

use super::live_app::{LiveApp, full_path};

const FIRST_COMMAND: &str = "echo typed before the first start";
const SECOND_COMMAND: &str = "echo typed before the second start";
const FISH_HISTORY: &str = ".local/share/fish/fish_history";

fn write_history(home: &Path, command: &str) {
    let file = home.join(FISH_HISTORY);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, format!("- cmd: {command}\n  when: 1700000000\n")).unwrap();
}

fn own_history(home: &Path) -> String {
    fs::read_to_string(home.join(".omegaterm/data/fish/data/fish/fish_history")).unwrap()
}

#[gpui::test]
fn history_is_copied_in_on_the_first_start_only(cx: &mut TestAppContext) {
    let files = TempDir::new().unwrap();
    let home = full_path(files.path());
    write_history(&home, FIRST_COMMAND);
    let mut app = LiveApp::start_in(&home, cx);
    app.wait_until("the import is remembered", |application| {
        application.remembered().history_imported
    });
    app.end();
    assert!(own_history(&home).contains(FIRST_COMMAND));

    write_history(&home, SECOND_COMMAND);
    let mut app = LiveApp::start_in(&home, cx);
    app.wait_for_every_shell();
    app.end();

    assert!(own_history(&home).contains(FIRST_COMMAND));
    assert!(!own_history(&home).contains(SECOND_COMMAND));
}
