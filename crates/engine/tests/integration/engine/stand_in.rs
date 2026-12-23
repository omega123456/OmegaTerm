use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crossbeam_channel::{Receiver, unbounded};
use omegaterm_engine::command_line::session::{
    OutputSource, PaneOutput, PaneSession, SessionLinks, SessionOptions, SessionPlaces,
    SessionSetup,
};
use omegaterm_engine::contract::events::EventReceiver;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::{PaneLaunch, ShellDescription, ShellId};
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::engine::{Engine, EngineSetup};
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};
use omegaterm_engine::terminal::pseudo_terminal::TerminalOutput;
use tempfile::TempDir;

use super::pane_tester::{PaneTester, Seen};

const RUNNABLE: u32 = 0o700;

pub type RecordedOutput = Arc<Mutex<Vec<u8>>>;

pub struct StandIn<'script> {
    pub shell: ShellId,
    pub script: &'script str,
    pub start_folder: Option<PathBuf>,
    pub settings: Settings,
    pub patience: Option<Duration>,
    pub prepare_home: fn(&Path),
    pub record: RecordedOutput,
}

impl<'script> StandIn<'script> {
    pub fn of(shell: ShellId, script: &'script str) -> Self {
        Self {
            shell,
            script,
            start_folder: None,
            settings: Settings::default(),
            patience: None,
            prepare_home: |_| {},
            record: RecordedOutput::default(),
        }
    }
}

pub fn start_program(shell: ShellId, script: &str) -> PaneTester {
    start(StandIn::of(shell, script))
}

fn note_shell_output(output: &PaneOutput, record: &RecordedOutput) {
    let is_from_shell = output.source == OutputSource::Shell;
    if let TerminalOutput::Bytes(bytes) = &output.output
        && is_from_shell
    {
        record.lock().unwrap().extend(bytes);
    }
}

fn record_shell_output(
    outputs: Receiver<PaneOutput>,
    record: RecordedOutput,
) -> Receiver<PaneOutput> {
    let (sender, recorded) = unbounded();
    thread::spawn(move || {
        for output in outputs {
            note_shell_output(&output, &record);
            let _ = sender.send(output);
        }
    });
    recorded
}

fn options(stand_in: &StandIn<'_>) -> SessionOptions {
    let usual = SessionOptions::new(&stand_in.settings, None);
    SessionOptions {
        patience: stand_in.patience.unwrap_or(usual.patience),
        ..usual
    }
}

pub fn start(stand_in: StandIn<'_>) -> PaneTester {
    start_in(TempDir::new().unwrap(), stand_in)
}

pub fn start_in(files: TempDir, stand_in: StandIn<'_>) -> PaneTester {
    let home = fs::canonicalize(files.path()).unwrap();
    let program = home.join("stand-in");
    fs::write(&program, stand_in.script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(RUNNABLE)).unwrap();
    (stand_in.prepare_home)(&home);
    let seen = Arc::new(Mutex::new(Seen::default()));
    let receiver = Arc::clone(&seen);
    let send_event: EventReceiver = Arc::new(move |event| receiver.lock().unwrap().take(event));
    let folders = PersonalFolders::in_home(&home);
    let bundled = BundledFolders::of_current_program().unwrap();
    let engine = Engine::start(EngineSetup {
        folders: folders.clone(),
        bundled: bundled.clone(),
        settings: stand_in.settings.clone(),
        send_event: Arc::clone(&send_event),
    })
    .unwrap();
    let (inputs, waiting_inputs) = unbounded();
    let (outputs, waiting_outputs) = unbounded();
    let waiting_outputs = record_shell_output(waiting_outputs, Arc::clone(&stand_in.record));
    let options = options(&stand_in);
    let pane = PaneId::unique();
    let setup = SessionSetup {
        launch: PaneLaunch {
            pane,
            shell: stand_in.shell.clone(),
            folder: stand_in.start_folder.unwrap_or_else(|| home.clone()),
            first_command: None,
        },
        shell: ShellDescription {
            id: stand_in.shell,
            program,
        },
        size: PaneSize::default(),
        palette: Arc::default(),
        options,
        places: SessionPlaces {
            folders,
            bundled,
            home: home.clone(),
        },
        links: SessionLinks {
            send_event,
            inputs: inputs.clone(),
            outputs,
        },
    };
    thread::spawn(move || {
        let session = PaneSession::start(setup).unwrap();
        session.run(&waiting_inputs, &waiting_outputs);
    });
    PaneTester {
        home,
        pane,
        engine,
        direct_inputs: Some(inputs),
        seen,
        _files: files,
    }
}
