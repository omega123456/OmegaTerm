use std::error::Error;
use std::fs;
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, unbounded};
use omegaterm_engine::contract::colours::ColourPalette;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::requests::{PaneRequest, Request, SearchRequest};
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::{PaneLaunch, Platform, ShellId};
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::engine::{Engine, EngineSetup};
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};
use omegaterm_engine::terminal::emulator::{Emulator, EmulatorSetup};
use omegaterm_engine::terminal::messages::Scanner;
use tempfile::TempDir;

const SIZE: PaneSize = PaneSize {
    columns: 120,
    rows: 40,
};
const SCROLLBACK_LINES: usize = 10_000;
const PRINTED_LINES: usize = 1_000_000;
const RUNS_OF_ONE_COMMAND: usize = 5;
const LONGEST_COMMAND: Duration = Duration::from_secs(60);

const SCANNED_SEQUENCES: usize = 100_000;
const SCANNER_RUNS: usize = 11;
const CHUNK_SIZES: [usize; 3] = [1_024, 4_096, 65_536];

const SNAPSHOTS: usize = 201;
const EQUAL_BEGINNING: &str =
    "the quick brown fox jumps over the lazy dog and runs away from it through the whole wide row";

struct SearchCase {
    name: &'static str,
    text: Option<&'static str>,
}

const SEARCH_CASES: [SearchCase; 3] = [
    SearchCase {
        name: "without a search",
        text: None,
    },
    SearchCase {
        name: "search without a match",
        text: Some("zebra"),
    },
    SearchCase {
        name: "search with 40,000 matches",
        text: Some("o"),
    },
];

struct ScannerCase {
    name: &'static str,
    sequence: &'static str,
}

const SCANNER_CASES: [ScannerCase; 3] = [
    ScannerCase {
        name: "plain text",
        sequence: "a line without any control sequence\r\n",
    },
    ScannerCase {
        name: "many titles",
        sequence: "\x1b]0;title\x07line\r\n",
    },
    ScannerCase {
        name: "many links",
        sequence: "\x1b]8;;file:///tmp/notes.txt\x1b\\notes.txt\x1b]8;;\x1b\\  ",
    },
];

const EMULATOR_RUNS: usize = 11;
const CHUNK_OF_EMULATOR: usize = 65_536;
const SHOWN_LINES: usize = 50_000;

struct EmulatorCase {
    name: &'static str,
    line: fn(usize) -> String,
}

const EMULATOR_CASES: [EmulatorCase; 3] = [
    EmulatorCase {
        name: "coloured text",
        line: coloured_line,
    },
    EmulatorCase {
        name: "text in Hindi",
        line: |number| format!("{number} हिन्दी में लिखा हुआ एक साधारण वाक्य\r\n"),
    },
    EmulatorCase {
        name: "many combining characters in one cell",
        line: |_| "\u{301}".repeat(EQUAL_BEGINNING.len()),
    },
];

struct RowsCase {
    name: &'static str,
    printed_between_snapshots: fn(usize) -> String,
}

const ROWS_CASES: [RowsCase; 3] = [
    RowsCase {
        name: "unchanged",
        printed_between_snapshots: |_| String::new(),
    },
    RowsCase {
        name: "scrolled by one line",
        printed_between_snapshots: numbered_line,
    },
    RowsCase {
        name: "all new with equal beginnings",
        printed_between_snapshots: |snapshot| {
            let rows = usize::from(SIZE.rows);
            let first_line = snapshot * rows;
            (first_line..first_line + rows).map(numbered_line).collect()
        },
    },
];

fn numbered_line(number: usize) -> String {
    format!("{EQUAL_BEGINNING} {number}\r\n")
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort_unstable();
    times[times.len() / 2]
}

fn megabytes_per_second(bytes: usize, time: Duration) -> u128 {
    let bytes = u128::try_from(bytes).unwrap();
    bytes / time.as_micros().max(1)
}

struct PrintedFile {
    folder: TempDir,
    bytes: usize,
}

impl PrintedFile {
    const NAME: &str = "printed.txt";

    fn write() -> Result<Self, Box<dyn Error>> {
        let folder = TempDir::new()?;
        let text: String = (0..PRINTED_LINES).map(coloured_line).collect();
        fs::write(folder.path().join(Self::NAME), &text)?;
        Ok(Self {
            folder,
            bytes: text.len(),
        })
    }

    fn path(&self) -> PathBuf {
        self.folder.path().join(Self::NAME)
    }
}

fn coloured_line(number: usize) -> String {
    format!("{number:>7} the \x1b[32mquick brown fox\x1b[0m jumps over the lazy dog {number}\r\n")
}

fn command_that_prints(file: &Path) -> String {
    if cfg!(windows) {
        return format!("cmd /c type \"{}\"", file.display());
    }
    format!("cat '{}'", file.display())
}

struct PrintingPane {
    pane: PaneId,
    engine: Engine,
    events: Receiver<Event>,
    _home: TempDir,
}

impl PrintingPane {
    fn start(command: String) -> Result<Self, Box<dyn Error>> {
        let home = TempDir::new()?;
        let (sender, events) = unbounded();
        let engine = Engine::start(EngineSetup {
            folders: PersonalFolders::in_home(home.path()),
            bundled: BundledFolders::of_current_program().ok_or("the bundled files are missing")?,
            settings: Settings::default(),
            send_event: Arc::new(move |event| {
                let _ = sender.send(event);
            }),
        })?;
        let pane = PaneId::unique();
        engine.request(Request::OpenPane {
            launch: PaneLaunch {
                pane,
                shell: ShellId::system_default(Platform::current()),
                folder: home.path().into(),
                first_command: Some(command),
                resumed_agent: None,
                is_agent_wanted_now: false,
            },
            size: SIZE,
        });
        Ok(Self {
            pane,
            engine,
            events,
            _home: home,
        })
    }

    fn search(&self, text: &str) {
        self.engine.request(Request::Pane {
            pane: self.pane,
            request: PaneRequest::Search(SearchRequest::Start(text.into())),
        });
    }

    fn time_of_command(&self) -> Result<Duration, Box<dyn Error>> {
        let mut events = std::iter::from_fn(|| self.events.recv_timeout(LONGEST_COMMAND).ok());
        events
            .find_map(|event| time_of_finished_command(&event))
            .ok_or_else(|| "the command did not finish".into())
    }
}

const fn time_of_finished_command(event: &Event) -> Option<Duration> {
    match event {
        Event::Pane {
            event: PaneEvent::CommandFinished(command),
            ..
        } => Some(command.duration),
        _ => None,
    }
}

fn time_to_print(file: &PrintedFile, case: &SearchCase) -> Result<Duration, Box<dyn Error>> {
    let pane = PrintingPane::start(command_that_prints(&file.path()))?;
    if let Some(text) = case.text {
        pane.search(text);
    }
    pane.time_of_command()
}

fn measure_output() -> Result<(), Box<dyn Error>> {
    let file = PrintedFile::write()?;
    println!("Output of a command through the whole engine");
    for case in &SEARCH_CASES {
        let times = (0..RUNS_OF_ONE_COMMAND)
            .map(|_| time_to_print(&file, case))
            .collect::<Result<_, _>>()?;
        let speed = megabytes_per_second(file.bytes, median(times));
        println!("  {}: {speed} MB/s", case.name);
    }
    Ok(())
}

fn time_to_scan(output: &[u8], chunk_size: usize) -> Duration {
    let mut scanner = Scanner::new("secret".into());
    let started = Instant::now();
    for chunk in output.chunks(chunk_size) {
        scanner.add(chunk);
        while !black_box(scanner.pieces_up_to_a_message()).is_empty() {}
    }
    started.elapsed()
}

fn measure_scanner() {
    println!("Scanner alone");
    for case in &SCANNER_CASES {
        let output = case.sequence.repeat(SCANNED_SEQUENCES);
        for chunk_size in CHUNK_SIZES {
            let times = (0..SCANNER_RUNS).map(|_| time_to_scan(output.as_bytes(), chunk_size));
            let speed = megabytes_per_second(output.len(), median(times.collect()));
            println!("  {}, {chunk_size} bytes at once: {speed} MB/s", case.name);
        }
    }
}

fn empty_emulator() -> Emulator {
    Emulator::new(EmulatorSetup {
        size: SIZE,
        scrollback_lines: SCROLLBACK_LINES,
        palette: Arc::new(ColourPalette::default()),
    })
}

fn time_to_show(output: &[u8]) -> Duration {
    let mut emulator = empty_emulator();
    let started = Instant::now();
    for chunk in output.chunks(CHUNK_OF_EMULATOR) {
        black_box(emulator.show(chunk));
    }
    started.elapsed()
}

fn measure_emulator() {
    println!("Emulator alone");
    for case in &EMULATOR_CASES {
        let output: String = (0..SHOWN_LINES).map(case.line).collect();
        let times = (0..EMULATOR_RUNS).map(|_| time_to_show(output.as_bytes()));
        let speed = megabytes_per_second(output.len(), median(times.collect()));
        println!("  {}: {speed} MB/s", case.name);
    }
}

fn time_of_snapshots(case: &RowsCase) -> Vec<Duration> {
    let mut emulator = empty_emulator();
    let full_screen: String = (0..SIZE.rows.into()).map(numbered_line).collect();
    emulator.show(full_screen.as_bytes());
    (0..SNAPSHOTS)
        .map(|snapshot| {
            emulator.show((case.printed_between_snapshots)(snapshot).as_bytes());
            time_of_rows(&mut emulator)
        })
        .collect()
}

fn time_of_rows(emulator: &mut Emulator) -> Duration {
    let started = Instant::now();
    black_box(emulator.rows(0..SIZE.rows.into()));
    started.elapsed()
}

fn measure_rows() {
    println!("Rows of one snapshot, {}x{}", SIZE.columns, SIZE.rows);
    for case in &ROWS_CASES {
        println!("  {}: {:?}", case.name, median(time_of_snapshots(case)));
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    measure_rows();
    measure_scanner();
    measure_emulator();
    measure_output()
}
