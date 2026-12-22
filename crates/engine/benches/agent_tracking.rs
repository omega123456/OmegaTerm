use std::error::Error;
use std::hint::black_box;
use std::path::Path;
use std::process::{Child, Command, ExitCode, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use omegaterm_engine::agents::catalogue::Catalogue;
use omegaterm_engine::agents::programs::{ProgramSource, RunningProgram, SystemPrograms};
use omegaterm_engine::agents::rules::{RuleFolders, RuleLibrary};
use omegaterm_engine::agents::tracker::{AgentKnowledge, AgentTracker, Moment};
use omegaterm_engine::contract::agents::{PaneFacts, PaneProcesses, ScreenText};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};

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
}

impl RunningPane {
    fn start() -> Result<Self, Box<dyn Error>> {
        let program = program_that_waits_for_its_input()
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        Ok(Self { program })
    }

    fn processes(&self) -> PaneProcesses {
        let program = self.program.id();
        PaneProcesses {
            shell: Some(program),
            foreground_group: Some(program),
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
    command.args(["/d", "/k", "cmd", "/d"]);
    command
}

struct ProgramsThatPoseAsAgents {
    system: SystemPrograms,
    agents: Vec<String>,
}

impl ProgramSource for ProgramsThatPoseAsAgents {
    fn programs_in(&mut self, panes: &[PaneProcesses]) -> Vec<Vec<RunningProgram>> {
        let found = self.system.programs_in(panes);
        assert!(found.iter().all(|programs| !programs.is_empty()));
        self.agents
            .iter()
            .map(|agent| RunningProgram {
                name: agent.clone(),
                arguments: Vec::new(),
            })
            .map(|program| vec![program])
            .collect()
    }
}

struct Simulation {
    tracker: AgentTracker,
    facts: Vec<PaneFacts>,
    screens: Vec<Arc<ScreenText>>,
    now: Instant,
    _panes: Vec<RunningPane>,
}

impl Simulation {
    fn new() -> Result<Self, Box<dyn Error>> {
        let bundled = BundledFolders::of_current_program().ok_or("the agents folder is missing")?;
        let nobody = PersonalFolders::in_home(Path::new("a home folder that does not exist"));
        let catalogue = Arc::new(Catalogue::load(&bundled.agents())?);
        let library = RuleLibrary::load(&catalogue, &RuleFolders::new(&bundled, &nobody));
        let agents = catalogue.descriptions().map(|agent| agent.id.0.clone());
        let panes: Vec<RunningPane> = (0..PANE_COUNT)
            .map(|_| RunningPane::start())
            .collect::<Result<_, _>>()?;
        let programs = ProgramsThatPoseAsAgents {
            system: programs_once_all_run(&panes)?,
            agents: agents.take(panes.len()).collect(),
        };
        let now = Instant::now();
        Ok(Self {
            tracker: AgentTracker::new(AgentKnowledge { catalogue, library }, Box::new(programs)),
            facts: panes.iter().map(|pane| facts_about(pane, now)).collect(),
            screens: moving_screens(),
            now,
            _panes: panes,
        })
    }

    fn run(&mut self, pace: &Pace) {
        for _ in 0..pace.seconds * OUTPUTS_PER_SECOND {
            thread::sleep(pace.pause_between_outputs);
            self.print_everywhere();
        }
    }

    fn print_everywhere(&mut self) {
        self.now += TIME_BETWEEN_OUTPUTS;
        self.screens.rotate_left(1);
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
    let processes: Vec<PaneProcesses> = panes.iter().map(RunningPane::processes).collect();
    let mut programs = SystemPrograms::new()?;
    let deadline = Instant::now() + LONGEST_START;
    while programs.programs_in(&processes).iter().any(Vec::is_empty) {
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
fn processor_time() -> Result<Duration, Box<dyn Error>> {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    let result = unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &raw mut time) };
    if result != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    let seconds = Duration::from_secs(time.tv_sec.try_into()?);
    Ok(seconds + Duration::from_nanos(time.tv_nsec.try_into()?))
}

#[cfg(windows)]
fn processor_time() -> Result<Duration, Box<dyn Error>> {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

    let [mut created, mut ended, mut in_system, mut in_program] = [FILETIME::default(); 4];
    unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &raw mut created,
            &raw mut ended,
            &raw mut in_system,
            &raw mut in_program,
        )
    }?;
    Ok(duration_of(in_system) + duration_of(in_program))
}

#[cfg(windows)]
fn duration_of(time: windows::Win32::Foundation::FILETIME) -> Duration {
    const NANOSECONDS_PER_UNIT: u64 = 100;
    let units = (u64::from(time.dwHighDateTime) << u32::BITS) | u64::from(time.dwLowDateTime);
    Duration::from_nanos(units * NANOSECONDS_PER_UNIT)
}

fn measure(simulation: &mut Simulation, pace: &Pace) -> Result<Duration, Box<dyn Error>> {
    let start = processor_time()?;
    simulation.run(pace);
    let time_per_second = (processor_time()? - start) / pace.seconds;
    let name = pace.name;
    println!("{name}: {time_per_second:?} of processor time per second");
    Ok(time_per_second)
}

fn main() -> Result<ExitCode, Box<dyn Error>> {
    println!("{PANE_COUNT} panes with constant output, at most {LARGEST_TIME_PER_SECOND:?}");
    let mut simulation = Simulation::new()?;
    let mut is_fast_enough = true;
    for pace in &PACES {
        is_fast_enough &= measure(&mut simulation, pace)? < LARGEST_TIME_PER_SECOND;
    }
    if is_fast_enough {
        return Ok(ExitCode::SUCCESS);
    }
    println!("This is too slow");
    Ok(ExitCode::FAILURE)
}
