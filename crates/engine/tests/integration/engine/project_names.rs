use std::fs;
use std::path::Path;

use omegaterm_engine::contract::events::PaneEvent;

use super::pane_tester::{PaneTester, Plan, default_shell};

pub fn write_repository(folder: &Path, branch: &str) {
    let repository = folder.join(".git");
    fs::create_dir_all(&repository).unwrap();
    let head = format!("ref: refs/heads/{branch}\n");
    fs::write(repository.join("HEAD"), head).unwrap();
}

pub fn projects(tester: &PaneTester) -> Vec<Option<String>> {
    let events = tester.pane_events().into_iter();
    events
        .filter_map(|event| match event {
            PaneEvent::ProjectChanged(project) => Some(project),
            _ => None,
        })
        .collect()
}

fn latest_project(tester: &PaneTester) -> Option<String> {
    projects(tester).pop().flatten()
}

pub fn latest_branch(tester: &PaneTester) -> Option<String> {
    let events = tester.pane_events().into_iter().rev();
    events
        .filter_map(|event| match event {
            PaneEvent::BranchChanged(branch) => Some(branch),
            _ => None,
        })
        .next()
        .flatten()
}

pub fn wait_for_project(tester: &PaneTester, project: &str) {
    tester.wait_until(&format!("the project is {project}"), |tester| {
        latest_project(tester).as_deref() == Some(project)
    });
}

#[test]
fn a_pane_tells_its_project_and_branch_from_the_start_and_follows_cd() {
    let tester = PaneTester::start(Plan {
        prepare_home: |home| {
            write_repository(home, "trunk");
            write_repository(&home.join("shop"), "main");
            fs::create_dir_all(home.join("shop/src")).unwrap();
        },
        ..Plan::for_shell(default_shell())
    });
    tester.wait_for_command_line();
    wait_for_project(&tester, "~");
    assert_eq!(latest_branch(&tester).as_deref(), Some("trunk"));

    tester.run("cd shop/src");
    wait_for_project(&tester, "shop");
    tester.wait_until("the branch has changed", |tester| {
        latest_branch(tester).as_deref() == Some("main")
    });
}

#[test]
fn moving_inside_a_project_never_shows_another_name() {
    let tester = PaneTester::start(Plan {
        prepare_home: |home| {
            write_repository(&home.join("shop"), "main");
            fs::create_dir_all(home.join("shop/src")).unwrap();
        },
        ..Plan::for_shell(default_shell())
    });
    tester.run("cd shop");
    wait_for_project(&tester, "shop");
    let changes = projects(&tester).len();

    tester.run("cd src");
    tester.run("true");

    assert_eq!(projects(&tester)[changes..], []);
}
