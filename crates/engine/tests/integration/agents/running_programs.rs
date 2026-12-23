use std::process::{Child, Command, Stdio};
use std::time::Duration;

use omegaterm_engine::agents::programs::{ProgramSource, RunningProgram, SystemPrograms};
#[cfg(windows)]
use omegaterm_engine::contract::activity::ExitStatus;
use omegaterm_engine::contract::agents::{AgentStatus, PaneProcesses};

use super::stage::{LOOK_TIME, Stage};

const A_MOMENT: Duration = Duration::from_millis(100);
const NO_SUCH_PROGRAM: u32 = 4_000_000;
#[cfg(windows)]
const STATUS_OF_A_KILLED_PROGRAM: ExitStatus = ExitStatus(1);

struct SleepingProgram {
    process: Child,
}

impl SleepingProgram {
    fn start() -> Self {
        let process = sleeping_command()
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        Self { process }
    }

    fn pane(&self) -> PaneProcesses {
        PaneProcesses {
            shell: Some(std::process::id()),
            foreground_group: Some(self.process.id()),
            known_programs: None,
        }
    }
}

impl Drop for SleepingProgram {
    fn drop(&mut self) {
        self.process.kill().unwrap();
        self.process.wait().unwrap();
    }
}

#[cfg(unix)]
const SLEEPING_PROGRAM: &str = "sleep";
#[cfg(unix)]
const SLEEPING_ARGUMENTS: [&str; 1] = ["31"];

#[cfg(windows)]
const SLEEPING_PROGRAM: &str = "ping";
#[cfg(windows)]
const SLEEPING_ARGUMENTS: [&str; 3] = ["-n", "31", "127.0.0.1"];

#[cfg(unix)]
fn sleeping_command() -> Command {
    use std::os::unix::process::CommandExt;

    const OWN_GROUP: i32 = 0;
    let mut command = Command::new(SLEEPING_PROGRAM);
    command.args(SLEEPING_ARGUMENTS).process_group(OWN_GROUP);
    command
}

#[cfg(windows)]
fn sleeping_command() -> Command {
    let mut command = Command::new(SLEEPING_PROGRAM);
    command.args(SLEEPING_ARGUMENTS);
    command
}

fn is_sleeping_program(program: &RunningProgram) -> bool {
    let has_its_name = program.name.to_lowercase().starts_with(SLEEPING_PROGRAM);
    has_its_name
        && program
            .arguments
            .ends_with(&SLEEPING_ARGUMENTS.map(str::to_owned))
}

#[test]
fn the_program_running_in_a_pane_is_found_with_its_arguments() {
    let sleeping = SleepingProgram::start();
    let mut programs = SystemPrograms::new().unwrap();
    let nothing = PaneProcesses::default();
    let ended = PaneProcesses {
        shell: Some(NO_SUCH_PROGRAM),
        foreground_group: Some(NO_SUCH_PROGRAM),
        known_programs: None,
    };

    for _ in 0..2 {
        let found = programs.programs_in(&[nothing.clone(), sleeping.pane(), ended.clone()]);
        assert_eq!(found.len(), 3);
        assert_eq!(found[0], []);
        assert!(found[1].iter().any(is_sleeping_program));
        assert_eq!(found[2], []);
    }
}

#[cfg(windows)]
#[test]
fn programs_that_the_pane_knows_are_not_searched_for() {
    let sleeping = SleepingProgram::start();
    let shell = std::process::id();
    let pane_knowing = |known_programs: Vec<u32>| PaneProcesses {
        known_programs: Some(known_programs),
        ..sleeping.pane()
    };
    let panes = [
        pane_knowing(vec![shell, sleeping.process.id()]),
        pane_knowing(vec![shell]),
    ];
    let found = SystemPrograms::new().unwrap().programs_in(&panes);
    assert_eq!(found[0].len(), 1);
    assert!(is_sleeping_program(&found[0][0]));
    assert_eq!(found[1], []);
}

#[cfg(windows)]
#[test]
fn a_followed_program_gives_its_exit_status_when_it_has_ended() {
    let sleeping = SleepingProgram::start();
    let programs = SystemPrograms::new().unwrap();
    let followed = programs.follow(sleeping.process.id()).unwrap();
    assert_eq!(followed.exit_status(), None);

    drop(sleeping);
    assert_eq!(followed.exit_status(), Some(STATUS_OF_A_KILLED_PROGRAM));
}

#[cfg(unix)]
#[test]
fn a_program_gives_no_exit_status_where_the_system_does_not_tell_it() {
    let sleeping = SleepingProgram::start();
    let programs = SystemPrograms::new().unwrap();

    assert!(programs.follow(sleeping.process.id()).is_none());
}

#[test]
fn an_ended_program_is_not_found_again() {
    let sleeping = SleepingProgram::start();
    let pane = sleeping.pane();
    let mut programs = SystemPrograms::new().unwrap();
    let found_while_running = programs.programs_in(std::slice::from_ref(&pane));
    assert!(found_while_running[0].iter().any(is_sleeping_program));

    drop(sleeping);
    let found_after_ending = programs.programs_in(&[pane]);
    assert!(!found_after_ending[0].iter().any(is_sleeping_program));
}

#[test]
fn programs_are_looked_up_once_a_second() {
    let mut stage = Stage::new();
    stage.start_command("vim");
    assert_eq!(stage.passes(), 1);

    stage.wait(LOOK_TIME - A_MOMENT);
    assert_eq!(stage.passes(), 1);

    stage.wait(A_MOMENT);
    assert_eq!(stage.passes(), 2);
    assert_eq!(stage.reports, []);
}

#[test]
fn programs_are_not_looked_up_while_nothing_runs() {
    let mut stage = Stage::new();
    stage.facts.processes.foreground_group = stage.facts.processes.shell;
    stage.wait(LOOK_TIME * 5);

    assert_eq!(stage.passes(), 0);
    assert_eq!(stage.next_update, None);
}

#[test]
fn one_missed_look_does_not_end_an_agent_but_two_do() {
    let mut stage = Stage::with_agent("claude");
    stage.end_program();
    stage.wait(LOOK_TIME);
    assert_eq!(stage.status(), Some(AgentStatus::Idle));

    stage.start_program("claude");
    stage.wait(LOOK_TIME);
    stage.end_program();
    stage.wait(LOOK_TIME);
    assert_eq!(stage.status(), Some(AgentStatus::Idle));

    stage.wait(LOOK_TIME);
    assert_eq!(stage.reports.last(), Some(&None));
}
