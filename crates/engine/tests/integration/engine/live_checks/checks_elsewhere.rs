use std::time::Instant;

use omegaterm_engine::contract::activity::ExitStatus;

use super::checks::start;
use super::commands::{ALIAS, Commands};
use crate::engine::pane_tester::PaneTester;

const OWN_FOLDER: &str = "own=$(mktemp -d) && cd \"$own\" && mkdir -p shop/.git shop/src 'some folder' \
     && touch 'some file' && echo 'ref: refs/heads/far' > shop/.git/HEAD";
const REMOVE_OWN_FOLDER: &str = "cd / && rm -rf \"$own\"";
const SHOWS_PRIVATE_FOLDER: &str = "echo \"private: $omegaterm_folder\"";
const PRIVATE_FOLDER_MARK: &str = "private: ";

fn is_at_home(tester: &PaneTester) -> bool {
    let command_line = tester.command_line();
    let prompt = command_line.lines().next().unwrap_or_default();
    prompt == "~" || prompt.ends_with(" ~")
}

fn wait_until_known(tester: &PaneTester, command: &str) {
    let asked = Instant::now();
    tester.ask_text(command);
    tester.wait_until(&format!("{command} is known"), |tester| {
        tester.has_command_line_colour(command, "fish_color_command")
    });
    println!("remark: {command} was known after {:.0?}", asked.elapsed());
    tester.press_control('u');
}

fn complete(tester: &PaneTester, typed: &str, expected: &str) {
    tester.wait_for_command_line();
    tester.ask_text(typed);
    tester.wait_for_typed(typed);
    tester.press_tab_until_completed(expected);
    tester.press_control('u');
}

pub fn knows_aliases_and_programs(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    tester.run(commands.make_alias);
    for command in [ALIAS, "ls", "mktemp"] {
        wait_until_known(&tester, command);
    }
}

pub fn completes_files_programs_and_git_commands(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    tester.run(OWN_FOLDER);
    complete(&tester, "cat some", r"some\ file");
    complete(&tester, "ls 'some fol", "ls 'some folder/");
    complete(&tester, "git check", "git checkout");
    wait_until_known(&tester, "mktemp");
    complete(&tester, "mktem", "mktemp");
    tester.run(REMOVE_OWN_FOLDER);
}

pub fn follows_folder_project_and_branch(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    tester.run(OWN_FOLDER);
    tester.run("cd shop/src");
    let place = tester.facts().place;
    assert_eq!(place.project.as_deref(), Some("shop"));
    assert_eq!(place.branch.as_deref(), Some("far"));
    assert!(tester.command_line().contains("/shop/src far"));
    tester.run("cd");
    assert!(is_at_home(&tester));
    tester.run(REMOVE_OWN_FOLDER);
}

pub fn ignores_a_faked_message(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    tester.run("cd");
    let faked = r"printf '\033]9278;ready;0;/usr\007\033]9278;wrong;ready;9;/usr;fake\007after\n'";
    let finished = tester.run(faked);
    assert_eq!(finished.exit_status, ExitStatus::SUCCESS);
    assert!(tester.output().contains("\nafter\n"));
    assert!(is_at_home(&tester));
}

pub fn private_folder_of(tester: &PaneTester) -> String {
    tester.run(SHOWS_PRIVATE_FOLDER);
    let output = tester.output();
    let folder = output
        .lines()
        .find_map(|row| row.strip_prefix(PRIVATE_FOLDER_MARK));
    folder.unwrap().into()
}
