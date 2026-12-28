use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crossbeam_channel::{Receiver, unbounded};
use omegaterm_engine::command_line::session::{
    OutputSource, PaneOutput, PaneSession, Patience, SessionLinks, SessionOptions, SessionPlaces,
    SessionSetup,
};
use omegaterm_engine::contract::events::EventReceiver;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::remote::RepeatableLogin;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::{PaneLaunch, ShellDescription, ShellId};
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::engine::{Engine, EngineSetup};
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};
use omegaterm_engine::terminal::pseudo_terminal::TerminalOutput;
use tempfile::TempDir;

use super::pane_tester::{PaneTester, Seen, usual_settings};
use crate::scripts_to_run::write_program;

const LONG_PATIENCE_FOR_CHANGES: Duration = Duration::from_secs(60);

pub type RecordedOutput = Arc<Mutex<Vec<u8>>>;

pub struct StandIn<'script> {
    pub shell: ShellId,
    pub script: &'script str,
    pub start_folder: Option<PathBuf>,
    pub settings: Settings,
    pub patience: Option<Duration>,
    pub patience_for_changes: Duration,
    pub prepare_home: fn(&Path),
    pub repeated_login: Option<fn(&Path) -> RepeatableLogin>,
    pub record: RecordedOutput,
}

impl<'script> StandIn<'script> {
    pub fn of(shell: ShellId, script: &'script str) -> Self {
        Self {
            shell,
            script,
            start_folder: None,
            settings: usual_settings(),
            patience: None,
            patience_for_changes: LONG_PATIENCE_FOR_CHANGES,
            prepare_home: |_| {},
            repeated_login: None,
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
    let patience = Patience {
        for_answers: stand_in.patience.unwrap_or(usual.patience.for_answers),
        for_changes: stand_in.patience_for_changes,
    };
    SessionOptions { patience, ..usual }
}

pub fn start(stand_in: StandIn<'_>) -> PaneTester {
    start_in(TempDir::new().unwrap(), stand_in)
}

pub fn start_in(files: TempDir, stand_in: StandIn<'_>) -> PaneTester {
    let home = fs::canonicalize(files.path()).unwrap();
    let program = home.join("stand-in");
    write_program(&program, stand_in.script);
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
    let repeated_login = stand_in.repeated_login.map(|login| login(&home));
    let launch = PaneLaunch {
        first_command: repeated_login.as_ref().map(|login| login.command.clone()),
        ..stand_in_launch(pane, &stand_in, &home)
    };
    let setup = SessionSetup {
        launch,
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
        strict_first_command: None,
        repeated_login,
    };
    thread::spawn(move || {
        let session = PaneSession::start(setup).unwrap();
        session.run(&waiting_inputs, waiting_outputs);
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

fn stand_in_launch(pane: PaneId, stand_in: &StandIn<'_>, home: &Path) -> PaneLaunch {
    PaneLaunch {
        pane,
        shell: stand_in.shell.clone(),
        folder: stand_in
            .start_folder
            .clone()
            .unwrap_or_else(|| home.to_path_buf()),
        first_command: None,
        resumed_agent: None,
        is_agent_wanted_now: false,
    }
}
