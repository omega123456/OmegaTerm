use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

use gpui::TestAppContext;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::identifiers::PaneId;
use tempfile::TempDir;

use crate::support::window_tester::WindowTester;

use super::live_app::full_path;
use super::live_window::{close, open_window_in, wait_for_the_command_line};

const NAME: &str = "my-idea";

fn git(folder: &Path, arguments: &[&str]) -> String {
    let person = ["-c", "user.name=A", "-c", "user.email=a@example.com"];
    let output = Command::new("git")
        .current_dir(folder)
        .args(person)
        .args(arguments)
        .stderr(Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success(), "git {arguments:?}");
    String::from_utf8(output.stdout).unwrap()
}

fn create_repository(folder: &Path) {
    fs::create_dir(folder).unwrap();
    git(folder, &["init", "--quiet", "--initial-branch=main"]);
    fs::write(folder.join("notes.txt"), "one\n").unwrap();
    git(folder, &["add", "."]);
    git(folder, &["commit", "--quiet", "--message=First"]);
}

fn go_to(folder: &Path, window: &mut WindowTester<'_>) {
    wait_for_the_command_line(window);
    let command = format!("cd \"{}\"", folder.display());
    window.cx.simulate_input(&command);
    window.press("enter");
}

fn wait_for_place(window: &mut WindowTester<'_>, worktree: Option<&str>) -> PaneId {
    window.wait_until("the pane is in the right working copy", |window| {
        let pane = window.focused_pane();
        window.change(|application, _| {
            let place = application.repository_of(pane);
            place.is_some_and(|place| place.worktree.as_deref() == worktree)
        })
    });
    window.focused_pane()
}

fn is_question_open(application: &Application) -> bool {
    application.question().is_some()
}

#[gpui::test]
fn a_worktree_is_made_used_and_removed_with_force(cx: &mut TestAppContext) {
    let home = TempDir::new().unwrap();
    let folder = full_path(home.path());
    let repository = folder.join("shop");
    create_repository(&repository);
    let mut window = open_window_in(&folder, cx);
    go_to(&repository, &mut window);
    let first_pane = wait_for_place(&mut window, None);

    window.click("new-tab-menu");
    window.choose_in_menu("New worktree");
    window.wait_until("the dialog is open", |window| {
        window.is_on_screen("worktree-branch")
    });
    window.type_instead(NAME);
    window.press("enter");
    window.wait_until("the tab is open", |window| {
        window.workspace().layout().tabs.len() == 2
    });
    let worktree = folder.join(".worktrees").join("shop").join(NAME);
    assert!(worktree.join("notes.txt").is_file());
    let new_pane = wait_for_place(&mut window, Some(NAME));
    assert_ne!(new_pane, first_pane);
    assert_eq!(window.shown_tab().name, NAME);

    fs::write(worktree.join("draft.txt"), "two\n").unwrap();
    let tab = window.shown_tab().id;
    window.right_click(&format!("tab-{tab}"));
    window.choose_in_menu("Close and remove worktree");
    window.wait_until("the question is asked", |window| {
        window.change(|application, _| is_question_open(application))
    });
    assert!(window.is_on_screen("changed: draft.txt"));
    window.click("Force remove");

    window.wait_until("the worktree is gone", |window| {
        window.change(|application, _| {
            let feedback = application.feedback();
            feedback.is_some_and(|feedback| feedback.text() == format!("{NAME} removed"))
        })
    });
    assert!(!worktree.exists());
    assert_eq!(window.focused_pane(), first_pane);
    assert_eq!(git(&repository, &["worktree", "list"]).lines().count(), 1);
    assert!(git(&repository, &["branch"]).contains(NAME));
    close(window);
}
