use std::process::Command;
use std::time::Instant;

use omegaterm_engine::contract::activity::{ExitStatus, PaneActivity};
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::input::NamedKey;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::{PaneLaunch, ShellId};
use omegaterm_engine::contract::snapshot::PaneSize;

use super::checks::{start, start_with};
use super::commands::{ALIAS, LINUX, first_distribution};
use super::live_checks;
use crate::engine::pane_tester::{PaneTester, Plan};

const OWN_FOLDER: &str = "own=$(mktemp -d) && cd \"$own\" && mkdir -p shop/.git shop/src 'some folder' \
     && touch 'some file' && echo 'ref: refs/heads/far' > shop/.git/HEAD";
const REMOVE_OWN_FOLDER: &str = "cd / && rm -rf \"$own\"";
const LINUX_ONLY_FOLDER: &str = "/usr/lib";
const SHOWS_PRIVATE_FOLDER: &str = "echo \"private: $omegaterm_folder\"";
const PRIVATE_FOLDER_MARK: &str = "private: ";

live_checks! {
    checks, LINUX =>
    runs_a_new_alias,
    keeps_quotes_and_comments,
    runs_several_lines,
    runs_a_here_document,
    reports_the_exit_status,
    reports_an_unknown_command,
    prints_accents_and_japanese,
    runs_a_very_long_line,
    stops_with_control_c,
    stops_visible_output_after_50_ms,
    stops_visible_output_after_400_ms,
    stops_visible_output_after_1500_ms,
    stops_hidden_output_after_50_ms,
    stops_hidden_output_after_400_ms,
    stops_hidden_output_after_1500_ms,
    answers_a_question,
    continues_an_unfinished_command,
    shows_output_before_the_ready_message,
    keeps_text_when_resized_to_60_columns_and_back,
    keeps_keys_typed_while_resized,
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
    tester.press_named(NamedKey::Escape);
    tester.press_control('u');
}

#[test]
fn knows_aliases_and_programs() {
    let Some(tester) = start(&LINUX) else {
        return;
    };
    tester.run(LINUX.make_alias);
    for command in [ALIAS, "ls", "mktemp"] {
        wait_until_known(&tester, command);
    }
}

#[test]
fn completes_files_programs_and_git_commands() {
    let Some(tester) = start(&LINUX) else {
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

#[test]
fn follows_folder_project_and_branch() {
    let Some(tester) = start(&LINUX) else {
        return;
    };
    tester.run(OWN_FOLDER);
    tester.run("cd shop/src");
    let place = tester.facts().place;
    assert_eq!(place.project.as_deref(), Some("shop"));
    assert_eq!(place.branch.as_deref(), Some("far"));
    assert!(tester.command_line().contains("/shop/src far"));
    tester.run("cd");
    assert!(tester.command_line().starts_with('~'));
    tester.run(REMOVE_OWN_FOLDER);
}

#[test]
fn ignores_a_faked_message() {
    let Some(tester) = start(&LINUX) else {
        return;
    };
    tester.run("cd");
    let faked = r"printf '\033]9278;ready;0;/usr\007\033]9278;wrong;ready;9;/usr;fake\007after\n'";
    let finished = tester.run(faked);
    assert_eq!(finished.exit_status, ExitStatus::SUCCESS);
    assert!(tester.output().contains("\nafter\n"));
    assert!(tester.command_line().starts_with('~'));
}

#[test]
fn shows_its_own_prompt() {
    let mut settings = Settings::default();
    settings.general.shell_prompt = true;
    let plan = Plan {
        settings,
        ..Plan::for_shell((LINUX.shell)())
    };
    let Some(tester) = start_with(plan) else {
        return;
    };
    tester.run("PS1='mine> '");
    tester.run("true");
    let command_line = tester.command_line();
    let first_words: String = command_line.chars().take(6).collect();
    println!("remark: the prompt begins with {first_words:?}");
    assert!(command_line.starts_with("mine>"), "{command_line}");
}

fn open_second_pane(tester: &PaneTester, folder: &str) -> PaneId {
    let pane = PaneId::unique();
    tester.engine.request(Request::OpenPane {
        launch: PaneLaunch {
            pane,
            shell: (LINUX.shell)(),
            folder: folder.into(),
            first_command: None,
        },
        size: PaneSize::default(),
    });
    pane
}

fn shown_folder_of(tester: &PaneTester, wanted: PaneId) -> Option<String> {
    let events = tester.events().into_iter().rev();
    let mut folders = events.filter_map(|event| match event {
        Event::Pane {
            pane,
            event: PaneEvent::ShownFolderChanged(folder),
        } if pane == wanted => folder,
        _ => None,
    });
    folders.next().map(|folder| folder.to_string())
}

#[test]
fn opens_in_its_linux_folder_or_else_at_home() {
    let Some(tester) = start(&LINUX) else {
        return;
    };
    for (folder, expected) in [
        (LINUX_ONLY_FOLDER, LINUX_ONLY_FOLDER),
        ("/gone/for/good", "~"),
    ] {
        let pane = open_second_pane(&tester, folder);
        tester.wait_until(&format!("a pane opens in {expected}"), |tester| {
            shown_folder_of(tester, pane).as_deref() == Some(expected)
        });
    }
}

fn private_folder_of(tester: &PaneTester) -> String {
    tester.run(SHOWS_PRIVATE_FOLDER);
    let output = tester.output();
    let folder = output
        .lines()
        .find_map(|row| row.strip_prefix(PRIVATE_FOLDER_MARK));
    folder.unwrap().into()
}

fn exists_in_linux(folder: &str) -> bool {
    let ShellId::Wsl(distribution) = (LINUX.shell)() else {
        return false;
    };
    let program = first_distribution().unwrap().program;
    let mut question = Command::new(program);
    question.args([
        "--distribution",
        &distribution,
        "--exec",
        "test",
        "-e",
        folder,
    ]);
    question.status().unwrap().success()
}

#[test]
fn leaves_no_folder_behind_after_exit() {
    let Some(tester) = start(&LINUX) else {
        return;
    };
    let folder = private_folder_of(&tester);
    assert!(exists_in_linux(&folder));
    tester.enter("exit");
    tester.wait_until("the folder is gone", |_| !exists_in_linux(&folder));
}

#[test]
fn leaves_no_folder_behind_after_the_pane_was_closed() {
    let Some(tester) = start(&LINUX) else {
        return;
    };
    let folder = private_folder_of(&tester);
    tester.enter("sleep 20");
    tester.wait_until("the command runs", |tester| tester.activity().is_running());
    tester.engine.request(Request::ClosePane(tester.pane));
    tester.wait_until("the folder is gone", |_| !exists_in_linux(&folder));
}

#[test]
fn takes_what_was_typed_during_the_start() {
    let plan = Plan::for_shell((LINUX.shell)());
    if first_distribution().is_none() {
        println!("left out: no Linux distribution is installed");
        return;
    }
    let tester = PaneTester::start(plan);
    tester.enter("echo typed early");
    tester.wait_until("the command has run once", |tester| {
        let output = tester.output();
        output.lines().filter(|row| *row == "typed early").count() == 1
    });
    tester.wait_for_command_line();
    assert_eq!(tester.activity(), PaneActivity::WaitingForCommand);
}
