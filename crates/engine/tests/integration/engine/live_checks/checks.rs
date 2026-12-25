use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use omegaterm_engine::agents::programs::{ProgramSource as _, SystemPrograms};
use omegaterm_engine::contract::activity::{ExitStatus, PaneActivity};
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::problems::Problem;
use omegaterm_engine::contract::requests::{PaneRequest, Request};
use omegaterm_engine::contract::snapshot::PaneSize;

use super::commands::{ALIAS, ALIAS_ANSWER, Commands, FAKED_MESSAGE_FILE, Place};
use super::passage::{NEVER_ASK, SERVER_VARIABLE};
use crate::engine::pane_tester::{PaneTester, Plan};

const LONGEST_TIME_TO_STOP: Duration = Duration::from_millis(1000);
const SEVERAL_LINES_ANSWER: [&str; 2] = ["line 1", "line 2"];
const ROUNDS: usize = 20;
const FIRST_MARK: u32 = 100_000;
const LONG_LINE_LENGTH: usize = 3000;
pub const INTERRUPTED: ExitStatus = ExitStatus(130);
#[cfg(windows)]
const PROGRAMS_FOUND: usize = 2;
#[cfg(unix)]
const PROGRAMS_FOUND: usize = 1;
const NOT_FOUND: ExitStatus = ExitStatus(127);

pub fn start(commands: &Commands) -> Option<PaneTester> {
    let place = (commands.place)();
    if place == Place::NoServer {
        println!("left out: {SERVER_VARIABLE} names no server");
        return None;
    }
    let tester = start_with(Plan {
        prepare_home: commands.prepare_home,
        ..Plan::for_shell((commands.shell)())
    })?;
    match place {
        Place::Server(server) => log_in(tester, &server),
        Place::ThisShell | Place::NoServer => Some(tester),
    }
}

fn log_in(tester: PaneTester, server: &str) -> Option<PaneTester> {
    let started = Instant::now();
    tester.enter(&format!("ssh {} {server}", NEVER_ASK.join(" ")));
    tester.wait_until("the login has ended or brought a command line", |tester| {
        is_on_a_server(tester) || !tester.finished_commands().is_empty()
    });
    if !is_on_a_server(&tester) {
        println!("left out: the server let nobody in without a question");
        return None;
    }
    show_time("the command line on the server came", started);
    Some(tester)
}

pub fn is_on_a_server(tester: &PaneTester) -> bool {
    let events = tester.pane_events().into_iter().rev();
    let mut servers = events.filter_map(|event| match event {
        PaneEvent::ServerChanged(server) => Some(server),
        _ => None,
    });
    let is_there = servers.next().flatten().is_some();
    is_there && tester.snapshot().command_line.is_some()
}

pub fn start_with(plan: Plan) -> Option<PaneTester> {
    show_warnings();
    let shell = plan.shell.clone();
    let started = Instant::now();
    let tester = PaneTester::start(plan);
    tester.wait_until("the shell is ready or missing", |tester| {
        let is_ready = tester.snapshot().command_line.is_some();
        is_ready || is_missing(tester)
    });
    if is_missing(&tester) {
        println!("left out: {} is not installed", shell.label());
        return None;
    }
    show_time("the first command line came", started);
    Some(tester)
}

fn show_time(happening: &str, since: Instant) {
    println!("remark: {happening} after {:.0?}", since.elapsed());
}

fn show_warnings() {
    let _ = log::set_logger(&WarningPrinter);
    log::set_max_level(log::LevelFilter::Warn);
}

struct WarningPrinter;

impl log::Log for WarningPrinter {
    fn enabled(&self, _metadata: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        println!("remark: {}", record.args());
    }

    fn flush(&self) {}
}

fn is_missing(tester: &PaneTester) -> bool {
    tester.events().iter().any(|event| {
        matches!(event, Event::ProblemFound(Problem::ShellNotStarted { reason, .. })
            if reason.contains("not installed"))
    })
}

pub fn expect_answer(commands: &Commands, command: &str, answer: &str) {
    let Some(tester) = start(commands) else {
        return;
    };
    let finished = tester.run(command);
    assert!(tester.output().contains(answer), "{}", tester.output());
    assert_eq!(finished.exit_status, ExitStatus::SUCCESS);
}

pub fn starts_in_the_folder(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    assert_eq!(tester.activity(), PaneActivity::WaitingForCommand);
    assert!(tester.command_line().starts_with('~'));
    assert!(!tester.output().contains("9278"));
}

pub fn runs_a_new_alias(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    tester.run(commands.make_alias);
    tester.run(ALIAS);
    let output = tester.output();
    let answer_rows = output.lines().filter(|row| *row == ALIAS_ANSWER);
    assert_eq!(answer_rows.count(), 1, "{output}");
}

pub fn changes_folder(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    let folder = tester.home.join("á b; c% [d]");
    fs::create_dir(&folder).unwrap();
    tester.run(&format!(
        "{} \"{}\"",
        commands.change_folder,
        folder.display()
    ));
    let reported: Vec<PathBuf> = tester
        .pane_events()
        .into_iter()
        .filter_map(|event| match event {
            PaneEvent::FolderChanged(folder) => Some(folder),
            _ => None,
        })
        .collect();
    assert_eq!(reported.last(), Some(&folder));
    assert!(tester.command_line().contains("á b; c% [d]"));
}

pub fn keeps_quotes_and_comments(commands: &Commands) {
    expect_answer(commands, commands.quotes, commands.quotes_answer);
}

pub fn runs_several_lines(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    let finished = tester.run(commands.several_lines);
    let output = tester.output();
    let printed_lines: Vec<&str> = output
        .lines()
        .filter(|row| SEVERAL_LINES_ANSWER.contains(row))
        .collect();
    assert_eq!(printed_lines, SEVERAL_LINES_ANSWER, "{output}");
    assert_eq!(finished.exit_status, ExitStatus::SUCCESS);
}

pub fn runs_a_here_document(commands: &Commands) {
    expect_answer(commands, commands.here_document, "hello 2");
}

pub fn reports_the_exit_status(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    let finished = tester.run(commands.fail);
    assert_eq!(finished.exit_status, ExitStatus(commands.failure));
    let mark = format!("exit {}", commands.failure);
    assert!(tester.command_line().contains(&mark));
    assert_eq!(
        tester.facts().command.last_exit_status,
        Some(finished.exit_status)
    );
}

pub fn reports_an_unknown_command(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    let finished = tester.run("crago");
    assert!(tester.output().contains(commands.unknown_answer));
    let has_posix_status = finished.exit_status == NOT_FOUND;
    assert!(has_posix_status || cfg!(windows));
}

pub fn prints_accents_and_japanese(commands: &Commands) {
    let command = format!("{} \"árvíz 日本 ok\"", commands.print);
    let Some(tester) = start(commands) else {
        return;
    };
    tester.run(&command);
    assert_eq!(tester.output().matches("árvíz 日本 ok").count(), 2);
}

pub fn runs_a_very_long_line(commands: &Commands) {
    let command = (commands.long_line)(LONG_LINE_LENGTH);
    expect_answer(
        commands,
        &command,
        &format!("{}\n", commands.long_line_answer),
    );
}

pub fn stops_with_control_c(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    tester.enter(commands.wait);
    tester.wait_until("the command is in front", PaneTester::is_program_in_front);
    tester.press_control('c');
    tester.wait_for_command_line();
    let finished = tester.finished_commands().remove(0);
    assert!(finished.exit_status == INTERRUPTED || cfg!(windows));
    assert!(tester.facts().last_interrupt_key.is_some());
}

pub fn answers_a_question(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    tester.enter(commands.ask);
    tester.wait_until("the question is asked", |tester| {
        tester.activity().is_running()
    });
    tester.enter("yes");
    tester.wait_for_command_line();
    assert!(tester.output().contains("got yes"), "{}", tester.output());
}

pub fn ignores_a_faked_message(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    let faked = "\x1b]9278;ready;0;/usr\x07\x1b]9278;wrong;ready;9;/usr;fake\x07\
                 \x1b]9278;wrong;prompt;C:\\Windows\x07after\n";
    fs::write(tester.home.join(FAKED_MESSAGE_FILE), faked).unwrap();
    let finished = tester.run(&format!("{} {FAKED_MESSAGE_FILE}", commands.show_file));
    assert_eq!(finished.exit_status, ExitStatus::SUCCESS);
    assert!(tester.command_line().starts_with('~'));
    assert!(tester.output().contains("after"));
    let has_moved = tester
        .pane_events()
        .iter()
        .any(|event| matches!(event, PaneEvent::FolderChanged(_)));
    assert!(!has_moved);
}

pub fn continues_an_unfinished_command(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    tester.enter(commands.unfinished);
    tester.wait_until("a line is added", |tester| {
        let snapshot = tester.snapshot();
        let cursor = snapshot.command_line.as_ref().and_then(|line| line.cursor);
        cursor.is_some_and(|cursor| cursor.visible_row == 2)
    });
    assert!(tester.command_line().contains(commands.unfinished));
    assert_eq!(tester.activity(), PaneActivity::WaitingForCommand);

    tester.enter(commands.rest);
    tester.wait_until("the command has finished", |tester| {
        !tester.finished_commands().is_empty()
    });
    tester.wait_for_command_line();
    let finished = tester.finished_commands().remove(0);
    assert_eq!(
        finished.text,
        Some(format!("{}\n{}", commands.unfinished, commands.rest))
    );
    assert!(tester.output().ends_with("first\nsecond\n") || cfg!(windows));
}

struct Interruption<'commands> {
    commands: &'commands Commands,
    command: &'static str,
    pressed_after: Duration,
}

impl Interruption<'_> {
    fn check(&self) {
        let Some(tester) = start(self.commands) else {
            return;
        };
        let entered = Instant::now();
        tester.enter(self.command);
        tester.wait_until("the command runs", |tester| tester.activity().is_running());
        show_time("the command began", entered);
        thread::sleep(self.pressed_after);
        let pressed = Instant::now();
        tester.press_control('c');
        tester.wait_until("the command has stopped", |tester| {
            !tester.finished_commands().is_empty()
        });
        show_time("the command stopped", pressed);
        tester.wait_for_command_line();
        let time_to_stop = pressed.elapsed();
        show_time("the command line was back", pressed);
        assert!(time_to_stop < LONGEST_TIME_TO_STOP);
    }
}

fn stops_visible_output(commands: &Commands, milliseconds: u64) {
    Interruption {
        commands,
        command: commands.visible_output,
        pressed_after: Duration::from_millis(milliseconds),
    }
    .check();
}

fn stops_hidden_output(commands: &Commands, milliseconds: u64) {
    Interruption {
        commands,
        command: commands.hidden_output,
        pressed_after: Duration::from_millis(milliseconds),
    }
    .check();
}

pub fn stops_visible_output_after_50_ms(commands: &Commands) {
    stops_visible_output(commands, 50);
}

pub fn stops_visible_output_after_400_ms(commands: &Commands) {
    stops_visible_output(commands, 400);
}

pub fn stops_visible_output_after_1500_ms(commands: &Commands) {
    stops_visible_output(commands, 1500);
}

pub fn stops_hidden_output_after_50_ms(commands: &Commands) {
    stops_hidden_output(commands, 50);
}

pub fn stops_hidden_output_after_400_ms(commands: &Commands) {
    stops_hidden_output(commands, 400);
}

pub fn stops_hidden_output_after_1500_ms(commands: &Commands) {
    stops_hidden_output(commands, 1500);
}

pub fn shows_output_before_the_ready_message(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    for round in 0..ROUNDS {
        let answer = format!("answer-{round}-end");
        tester.run(&format!("{} {answer}", commands.print));
        let output = tester.output();
        let has_answer = output.lines().any(|row| row == answer);
        assert!(has_answer, "round {round} was late\n{output}");
    }
}

pub fn keeps_text_when_resized_to_60_columns_and_back(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    let usual_size = tester.snapshot().size;
    tester.run(commands.numbered_rows);
    for columns in [60, usual_size.columns] {
        let size = PaneSize {
            columns,
            ..usual_size
        };
        tester.ask(PaneRequest::Resize(size));
        tester.wait_until("the pane has its new size", |tester| {
            tester.snapshot().size == size
        });
        tester.wait_until("every row is there once", has_every_row_once);
    }
}

pub fn keeps_keys_typed_while_resized(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    let usual_size = tester.snapshot().size;
    for (round, columns) in (0..ROUNDS).zip([60, usual_size.columns].into_iter().cycle()) {
        let typed = format!("echo round-{round}-end");
        tester.ask(PaneRequest::Resize(PaneSize {
            columns,
            ..usual_size
        }));
        tester.type_text(&typed);
        tester.wait_for_typed(&typed);
        tester.wait_until("the command has its colour", |tester| {
            tester.has_command_line_colour("echo", "fish_color_command")
        });
        tester.press_control('u');
        tester.wait_until("the line is empty", |tester| {
            !tester.command_line().contains("round")
        });
    }
}

fn has_every_row_once(tester: &PaneTester) -> bool {
    let output = tester.output();
    let count = |row: usize| {
        let text = format!("row {row} of nine");
        output.lines().filter(|line| *line == text).count()
    };
    (1..=9).all(|row| count(row) == 1)
}

pub fn leaves_no_program_behind(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    let mark = FIRST_MARK + std::process::id();
    tester.enter(&(commands.two_programs)(mark));
    tester.wait_until("both programs run", |_| programs_with(mark) == 2);
    assert_eq!(programs_found_in_pane(&tester, mark), PROGRAMS_FOUND);
    tester.engine.request(Request::ClosePane(tester.pane));
    tester.wait_until("both programs are gone", |_| programs_with(mark) == 0);
}

fn programs_found_in_pane(tester: &PaneTester, mark: u32) -> usize {
    let pane = tester.facts().processes;
    let way = pane
        .known_programs
        .as_ref()
        .map_or("searched for", |_| "known");
    println!("remark: the programs of the pane are {way}");
    let mark = mark.to_string();
    SystemPrograms::new()
        .unwrap()
        .programs_in(&[pane])
        .iter()
        .flatten()
        .filter(|program| program.arguments.contains(&mark))
        .count()
}

fn programs_with(mark: u32) -> usize {
    let mark = mark.to_string();
    let is_marked_program = |line: &&str| {
        let is_program = line.starts_with("sleep") || line.to_lowercase().contains("ping");
        is_program && line.contains(&mark) && !line.contains("CommandLine")
    };
    running_programs()
        .lines()
        .map(str::trim)
        .filter(is_marked_program)
        .count()
}

#[cfg(unix)]
fn running_programs() -> String {
    answer_of(Command::new("/bin/ps").args(["-axo", "args"]))
}

#[cfg(windows)]
fn running_programs() -> String {
    let question = "(Get-CimInstance Win32_Process -Filter \"Name='ping.exe'\").CommandLine";
    answer_of(Command::new("powershell.exe").args(["-NoProfile", "-Command", question]))
}

fn answer_of(command: &mut Command) -> String {
    let answer = command.output().unwrap();
    String::from_utf8_lossy(&answer.stdout).into_owned()
}
