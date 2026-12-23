use std::fs;
use std::process::Command;

use omegaterm_engine::contract::shells::ShellId;

use super::pane_tester::{PaneTester, Plan, default_shell};
use super::project_names::{latest_branch, projects, wait_for_project, write_repository};
use super::stand_in;

const PLAIN_SHELL: &str = "#!/bin/bash\nexec /bin/bash --norc --noprofile -i\n";

#[test]
fn a_root_folder_shows_its_path_and_no_branch() {
    let tester = PaneTester::start(Plan {
        prepare_home: |home| write_repository(home, "main"),
        ..Plan::for_shell(default_shell())
    });
    tester.run("cd /");

    wait_for_project(&tester, "/");
    tester.wait_until("there is no branch", |tester| {
        latest_branch(tester).is_none()
    });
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
