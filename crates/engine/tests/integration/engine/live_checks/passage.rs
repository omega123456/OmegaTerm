mod by_hand;
mod differences;
#[cfg(unix)]
mod stand_ins;
mod trial;
mod typing_mode;

use std::time::Duration;

#[cfg(windows)]
use omegaterm_engine::contract::shells::{Platform, ShellId};
#[cfg(windows)]
use omegaterm_engine::shells::catalogue::PlacesToLook;

use trial::{Interruption, Patience, Person, Route, passed_text, script};

const SERVER_VARIABLE: &str = "OMEGATERM_CHECK_SERVER";
const NEVER_ASK: [&str; 4] = ["-o", "BatchMode=yes", "-o", "ConnectTimeout=4"];
const HOW_TO_START_BY_HAND: &str =
    "start the trial by hand and answer the questions of ssh there: pnpm check:ssh <server>";
const AUTOMATIC: Patience = Patience {
    login: Some(Duration::from_secs(4)),
    answer: Duration::from_secs(3),
};

fn route(arguments: &[&str]) -> Route {
    Route {
        arguments: arguments.iter().map(ToString::to_string).collect(),
        script,
        patience: AUTOMATIC,
        person: Person::nobody(),
    }
}

fn route_to_server(options: &[&str], server: &str) -> Route {
    let arguments = [&["ssh"], options, &["-t", server]].concat();
    Route {
        script: |secret| format!("exec sh -c '{}'", script(secret)),
        ..route(&arguments)
    }
}

fn expect_no_differences(differences: &[String]) {
    for difference in differences {
        println!("remark: {difference}");
    }
    assert!(differences.is_empty(), "something arrived changed");
    println!("remark: {}", passed_text());
}

fn check_server(options: &[&str], server: &str) {
    match trial::run(route_to_server(options, server)) {
        Ok(differences) => expect_no_differences(&differences),
        Err(interruption) => println!("left out: {}", why_not_begun(interruption)),
    }
}

fn why_not_begun(interruption: Interruption) -> String {
    format!("the login didn't succeed without help ({interruption}), so {HOW_TO_START_BY_HAND}")
}

#[test]
fn a_server_gets_everything_that_is_typed() {
    let Ok(server) = std::env::var(SERVER_VARIABLE) else {
        println!("left out: {SERVER_VARIABLE} names no server");
        return;
    };
    check_server(&NEVER_ASK, &server);
}

#[cfg(windows)]
#[test]
fn a_linux_distribution_gets_everything_that_is_typed() {
    let shells = PlacesToLook::on_this_computer().shells(Platform::current());
    let first_distribution = shells.iter().find_map(|shell| match &shell.id {
        ShellId::Wsl(distribution) => Some((&shell.program, distribution)),
        _ => None,
    });
    let Some((program, distribution)) = first_distribution else {
        println!("left out: no Linux distribution is installed");
        return;
    };
    let program = program.to_string_lossy();
    let arguments = [
        &program,
        "--distribution",
        distribution,
        "--exec",
        "sh",
        "-c",
    ];
    let differences = trial::run(route(&arguments))
        .unwrap_or_else(|interruption| panic!("the trial didn't begin, because {interruption}"));
    expect_no_differences(&differences);
}

#[cfg(unix)]
#[test]
fn this_computer_gets_everything_that_is_typed() {
    let differences = trial::run(route(&["sh", "-c"])).unwrap();
    expect_no_differences(&differences);
}
