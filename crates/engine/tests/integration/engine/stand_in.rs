use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};
use std::thread;

use crossbeam_channel::unbounded;
use omegaterm_engine::command_line::session::{
    PaneSession, SessionLinks, SessionOptions, SessionPlaces, SessionSetup,
};
use omegaterm_engine::contract::events::EventReceiver;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::{PaneLaunch, ShellDescription, ShellId};
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::engine::{Engine, EngineSetup};
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};
use tempfile::TempDir;

use super::pane_tester::{PaneTester, Seen};

const RUNNABLE: u32 = 0o700;

pub fn start_program(shell: ShellId, script: &str) -> PaneTester {
    let files = TempDir::new().unwrap();
    let home = fs::canonicalize(files.path()).unwrap();
    let program = home.join("stand-in");
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(RUNNABLE)).unwrap();
    let seen = Arc::new(Mutex::new(Seen::default()));
    let receiver = Arc::clone(&seen);
    let send_event: EventReceiver = Arc::new(move |event| receiver.lock().unwrap().take(event));
    let folders = PersonalFolders::in_home(&home);
    let bundled = BundledFolders::of_current_program().unwrap();
    let engine = Engine::start(EngineSetup {
        folders: folders.clone(),
        bundled: bundled.clone(),
        settings: Settings::default(),
        send_event: Arc::clone(&send_event),
    })
    .unwrap();
    let (inputs, waiting_inputs) = unbounded();
    let (outputs, waiting_outputs) = unbounded();
    let pane = PaneId::unique();
    let setup = SessionSetup {
        launch: PaneLaunch {
            pane,
            shell: shell.clone(),
            folder: home.clone(),
            first_command: None,
        },
        shell: ShellDescription { id: shell, program },
        size: PaneSize::default(),
        palette: Arc::default(),
        options: SessionOptions::new(&Settings::default(), None),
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
