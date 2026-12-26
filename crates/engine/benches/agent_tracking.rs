use std::error::Error;
use std::hint::black_box;
use std::io::Write;
use std::path::Path;
use std::process::{Child, Command, ExitCode, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use omegaterm_engine::agents::catalogue::Catalogue;
use omegaterm_engine::agents::login::Variables;
use omegaterm_engine::agents::programs::{
    FollowedProgram, ProgramSource, RunningProgram, SystemPrograms,
};
use omegaterm_engine::agents::rules::{RuleFolders, RuleLibrary};
use omegaterm_engine::agents::tracker::{AgentKnowledge, AgentTracker, Moment};
use omegaterm_engine::contract::agents::{PaneFacts, PaneProcesses, ScreenText};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};
use omegaterm_engine::terminal::programs::StartedPrograms;

const PANE_COUNT: u32 = 20;
const TIME_BETWEEN_OUTPUTS: Duration = Duration::from_millis(50);
const OUTPUTS_PER_SECOND: u32 = 20;
const LINES_ABOVE_THE_AGENT: usize = 40;
const LONGEST_START: Duration = Duration::from_secs(10);
const TIME_BETWEEN_START_CHECKS: Duration = Duration::from_millis(20);
const LARGEST_TIME_PER_SECOND: Duration = Duration::from_millis(5);

const SCREENS: [&str; 3] = [
    include_str!("../tests/integration/agents/screens/claude-working.txt"),
    include_str!("../tests/integration/agents/screens/codex-working.txt"),
    include_str!("../tests/integration/agents/screens/gemini-working.txt"),
];

struct Pace {
    name: &'static str,
    seconds: u32,
    pause_between_outputs: Duration,
}

const PACES: [Pace; 2] = [
    Pace {
        name: "without pauses",
        seconds: 120,
        pause_between_outputs: Duration::ZERO,
    },
    Pace {
        name: "in real time",
        seconds: 20,
        pause_between_outputs: TIME_BETWEEN_OUTPUTS,
    },
];

struct RunningPane {
    program: Child,
    started: StartedPrograms,
}

impl RunningPane {
    fn start() -> Result<Self, Box<dyn Error>> {
        let mut program = program_that_waits_for_its_input()
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let started = StartedPrograms::of_shell(program.id())?;
        let keyboard = program.stdin.as_mut().ok_or("the program has no input")?;
        keyboard.write_all(COMMAND_THAT_STARTS_ANOTHER_PROGRAM)?;
        Ok(Self { program, started })
    }

    fn processes(&self) -> PaneProcesses {
        let program = self.program.id();
        PaneProcesses {
            shell: Some(program),
            foreground_group: Some(program),
            known_programs: self.started.known_programs(),
        }
    }
}

impl Drop for RunningPane {
    fn drop(&mut self) {
        drop(self.program.stdin.take());
        let _ = self.program.wait();
    }
}

#[cfg(unix)]
const COMMAND_THAT_STARTS_ANOTHER_PROGRAM: &[u8] = b"";
#[cfg(windows)]
const COMMAND_THAT_STARTS_ANOTHER_PROGRAM: &[u8] = b"cmd /d\r\n";

#[cfg(unix)]
fn program_that_waits_for_its_input() -> Command {
    use std::os::unix::process::CommandExt;

    const OWN_GROUP: i32 = 0;
    let mut command = Command::new("cat");
    command.process_group(OWN_GROUP);
    command
}

#[cfg(windows)]
fn program_that_waits_for_its_input() -> Command {
    let mut command = Command::new("cmd");
    command.arg("/d");
    command
}

struct ProgramsThatPoseAsAgents {
    system: SystemPrograms,
    agents: Vec<String>,
    clock: ProcessorClock,
    time_to_find: Arc<Mutex<Duration>>,
}

impl ProgramSource for ProgramsThatPoseAsAgents {
    fn programs_in(&mut self, panes: &[PaneProcesses]) -> Vec<Vec<RunningProgram>> {
        let start = self.clock.now();
        let found = self.system.programs_in(panes);
        *self.time_to_find.lock().unwrap() += self.clock.now() - start;
        assert!(found.iter().all(|programs| !programs.is_empty()));
        self.agents
            .iter()
            .map(|agent| RunningProgram {
                name: agent.clone(),
                ..RunningProgram::default()
            })
            .map(|program| vec![program])
            .collect()
    }

    fn follow(&self, program: u32) -> Option<Box<dyn FollowedProgram>> {
        self.system.follow(program)
    }

    fn variables_of(&self, program: u32) -> Option<Variables> {
        self.system.variables_of(program)
    }

    fn second_of_start(&self, program: u32) -> Option<u64> {
        self.system.second_of_start(program)
    }
}

struct Simulation {
    tracker: AgentTracker,
    facts: Vec<PaneFacts>,
    screens: Vec<Arc<ScreenText>>,
    now: Instant,
    panes: Vec<RunningPane>,
    time_to_find_programs: Arc<Mutex<Duration>>,
}

impl Simulation {
    fn new(clock: ProcessorClock) -> Result<Self, Box<dyn Error>> {
        let bundled = BundledFolders::of_current_program().ok_or("the agents folder is missing")?;
        let nobody = PersonalFolders::in_home(Path::new("a home folder that does not exist"));
        let catalogue = Arc::new(Catalogue::load(&bundled.agents())?);
        let library = RuleLibrary::load(&catalogue, &RuleFolders::new(&bundled, &nobody));
        let agents = catalogue.descriptions().map(|agent| agent.id.0.clone());
        let panes: Vec<RunningPane> = (0..PANE_COUNT)
            .map(|_| RunningPane::start())
            .collect::<Result<_, _>>()?;
        let time_to_find_programs = Arc::default();
        let programs = ProgramsThatPoseAsAgents {
            system: programs_once_all_run(&panes)?,
            agents: agents.take(panes.len()).collect(),
            clock,
            time_to_find: Arc::clone(&time_to_find_programs),
        };
        let now = Instant::now();
        Ok(Self {
            tracker: AgentTracker::new(AgentKnowledge { catalogue, library }, Box::new(programs)),
            facts: panes.iter().map(|pane| facts_about(pane, now)).collect(),
            screens: moving_screens(),
            now,
            panes,
            time_to_find_programs,
        })
    }

    fn run(&mut self, pace: &Pace) {
        for _ in 0..pace.seconds * OUTPUTS_PER_SECOND {
            thread::sleep(pace.pause_between_outputs);
            self.print_everywhere();
        }
    }

    fn take_time_to_find_programs(&self) -> Duration {
        std::mem::take(&mut self.time_to_find_programs.lock().unwrap())
    }

    fn print_everywhere(&mut self) {
        self.now += TIME_BETWEEN_OUTPUTS;
        self.screens.rotate_left(1);
        for (facts, pane) in self.facts.iter_mut().zip(&self.panes) {
            facts.processes = pane.processes();
        }
        for (facts, screen) in self.facts.iter_mut().zip(self.screens.iter().cycle()) {
            facts.screen.live_bottom = Arc::clone(screen);
            facts.screen.last_output = Some(self.now);
        }
        let moment = Moment {
            instant: self.now,
            clock: SystemTime::UNIX_EPOCH,
        };
        black_box(self.tracker.update(&self.facts, moment));
    }
}

fn programs_once_all_run(panes: &[RunningPane]) -> Result<SystemPrograms, Box<dyn Error>> {
    let mut programs = SystemPrograms::new()?;
    let mut has_empty_pane = || {
        let processes: Vec<PaneProcesses> = panes.iter().map(RunningPane::processes).collect();
        programs.programs_in(&processes).iter().any(Vec::is_empty)
    };
    let deadline = Instant::now() + LONGEST_START;
    while has_empty_pane() {
        if Instant::now() > deadline {
            return Err("the programs in the panes did not start".into());
        }
        thread::sleep(TIME_BETWEEN_START_CHECKS);
    }
    Ok(programs)
}

fn facts_about(pane: &RunningPane, now: Instant) -> PaneFacts {
    let mut facts = PaneFacts::new(PaneId::unique());
    facts.processes = pane.processes();
    facts.command.running_since = Some(now);
    facts
}

fn moving_screens() -> Vec<Arc<ScreenText>> {
    SCREENS
        .iter()
        .flat_map(|screen| (0..OUTPUTS_PER_SECOND).map(|step| screen_at(screen, step)))
        .collect()
}

fn screen_at(screen: &str, step: u32) -> Arc<ScreenText> {
    let output = format!("step {step}: compiling a package with a long name and many options");
    let lines_above = std::iter::repeat_n(output, LINES_ABOVE_THE_AGENT);
    Arc::new(ScreenText {
        lines: lines_above
            .chain(screen.lines().map(str::to_owned))
            .collect(),
    })
}

#[cfg(unix)]
#[derive(Clone, Copy)]
struct ProcessorClock;

#[cfg(unix)]
impl ProcessorClock {
    const fn start() -> Self {
        Self
    }

    fn now(self) -> Duration {
        let mut time = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        let result = unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &raw mut time) };
        assert_eq!(result, 0, "the processor time could not be read");
        let seconds = Duration::from_secs(time.tv_sec.try_into().unwrap());
        seconds + Duration::from_nanos(time.tv_nsec.try_into().unwrap())
    }
}

#[cfg(windows)]
#[derive(Clone, Copy)]
struct ProcessorClock {
    cycles_per_second: u128,
}

#[cfg(windows)]
impl ProcessorClock {
    fn start() -> Self {
        const TIME_TO_COUNT: Duration = Duration::from_millis(200);
        let first_cycle = cycles_of_this_thread();
        let started = Instant::now();
        while started.elapsed() < TIME_TO_COUNT {
            std::hint::spin_loop();
        }
        let cycles = u128::from(cycles_of_this_thread() - first_cycle);
        Self {
            cycles_per_second: cycles * Duration::from_secs(1).as_nanos()
                / started.elapsed().as_nanos(),
        }
    }

    fn now(self) -> Duration {
        let nanoseconds = u128::from(cycles_of_this_program()) * Duration::from_secs(1).as_nanos()
            / self.cycles_per_second;
        Duration::from_nanos(nanoseconds.try_into().unwrap())
    }
}

#[cfg(windows)]
fn cycles_of_this_thread() -> u64 {
    use windows::Win32::System::Threading::GetCurrentThread;
    use windows::Win32::System::WindowsProgramming::QueryThreadCycleTime;

    let mut cycles = 0;
    unsafe { QueryThreadCycleTime(GetCurrentThread(), &raw mut cycles) }.unwrap();
    cycles
}

#[cfg(windows)]
fn cycles_of_this_program() -> u64 {
    use windows::Win32::System::Threading::GetCurrentProcess;
    use windows::Win32::System::WindowsProgramming::QueryProcessCycleTime;

    let mut cycles = 0;
    unsafe { QueryProcessCycleTime(GetCurrentProcess(), &raw mut cycles) }.unwrap();
    cycles
}

struct Measurement {
    simulation: Simulation,
    clock: ProcessorClock,
}

impl Measurement {
    fn time_per_second(&mut self, pace: &Pace) -> Duration {
        let start = self.clock.now();
        self.simulation.run(pace);
        let time_per_second = (self.clock.now() - start) / pace.seconds;
        let time_to_find = self.simulation.take_time_to_find_programs() / pace.seconds;
        println!(
            "{}: {time_per_second:?} of processor time per second, {time_to_find:?} of it to find programs",
            pace.name
        );
        time_per_second
    }
}

fn main() -> Result<ExitCode, Box<dyn Error>> {
    println!("{PANE_COUNT} panes with constant output, at most {LARGEST_TIME_PER_SECOND:?}");
    let clock = ProcessorClock::start();
    let simulation = Simulation::new(clock)?;
    let mut measurement = Measurement { simulation, clock };
    let mut is_fast_enough = true;
    for pace in &PACES {
        is_fast_enough &= measurement.time_per_second(pace) < LARGEST_TIME_PER_SECOND;
    }
    if is_fast_enough {
        return Ok(ExitCode::SUCCESS);
    }
    println!("This is too slow");
    Ok(ExitCode::FAILURE)
}
