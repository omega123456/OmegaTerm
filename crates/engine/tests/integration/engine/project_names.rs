use std::fs;
use std::path::Path;
use std::process::Command;

use omegaterm_engine::contract::events::PaneEvent;
use omegaterm_engine::contract::shells::ShellId;

use super::pane_tester::{PaneTester, Plan, default_shell};
use super::stand_in;

const PLAIN_SHELL: &str = "#!/bin/bash\nexec /bin/bash --norc --noprofile -i\n";

fn write_repository(folder: &Path, branch: &str) {
    let repository = folder.join(".git");
    fs::create_dir_all(&repository).unwrap();
    let head = format!("ref: refs/heads/{branch}\n");
    fs::write(repository.join("HEAD"), head).unwrap();
}

fn projects(tester: &PaneTester) -> Vec<Option<String>> {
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

fn latest_branch(tester: &PaneTester) -> Option<String> {
    let events = tester.pane_events().into_iter().rev();
    events
        .filter_map(|event| match event {
            PaneEvent::BranchChanged(branch) => Some(branch),
            _ => None,
        })
        .next()
        .flatten()
}

fn wait_for_project(tester: &PaneTester, project: &str) {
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
    tester.run("cd /");
    wait_for_project(&tester, "/");
    tester.wait_until("there is no branch", |tester| {
        latest_branch(tester).is_none()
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

#[test]
fn a_folder_that_answers_slowly_never_holds_up_typing() {
    let tester = PaneTester::start(Plan {
        prepare_home: |home| {
            let made = Command::new("mkfifo").arg(home.join(".git")).status();
            assert!(made.unwrap().success());
            fs::create_dir(home.join("repository")).unwrap();
            fs::write(home.join("repository/HEAD"), "ref: refs/heads/main\n").unwrap();
        },
        ..Plan::for_shell(default_shell())
    });
    tester.wait_for_command_line();
    wait_for_project(&tester, "~");
    tester.ask_text("echo quick");
    tester.wait_for_typed("echo quick");
    assert!(!tester.command_line().contains("main"));

    fs::write(tester.home.join(".git"), "gitdir: repository\n").unwrap();

    tester.wait_for_typed("~ main");
    assert_eq!(latest_branch(&tester).as_deref(), Some("main"));
    tester.wait_for_typed("echo quick");
}

#[test]
fn a_plain_terminal_has_no_project_until_its_shell_tells_the_folder() {
    let tester = stand_in::start_program(ShellId::GitBash, PLAIN_SHELL);
    tester.wait_for_output("$");
    assert_eq!(projects(&tester), []);
    assert_eq!(tester.facts().place.project, None);

    tester.enter(r"printf '\033]7;file:///usr/lib\007'");

    wait_for_project(&tester, "lib");
}

#[test]
fn a_linux_folder_is_never_looked_up_on_this_computer() {
    let tester = stand_in::start_program(ShellId::Wsl("Ubuntu".into()), PLAIN_SHELL);
    tester.wait_for_output("$");
    write_repository(&tester.home, "main");
    fs::create_dir(tester.home.join("inner")).unwrap();

    let folder = tester.home.join("inner").display().to_string();
    tester.enter(&format!(r"printf '\033]7;file://{folder}\007'"));

    wait_for_project(&tester, "inner");
    assert_eq!(latest_branch(&tester), None);
}
