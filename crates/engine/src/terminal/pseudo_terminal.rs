use std::io::{Read, Write};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender, bounded, unbounded};
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use thiserror::Error;

use super::programs::StartedPrograms;
use crate::contract::activity::ExitStatus;
use crate::contract::snapshot::PaneSize;

const READ_BUFFER_BYTES: usize = 65_536;
const LONGEST_WAIT_FOR_LAST_OUTPUT: Duration = Duration::from_millis(100);

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TerminalOutput {
    Bytes(Vec<u8>),
    Ended(ProgramEnd),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProgramEnd {
    pub exit_status: ExitStatus,
    pub signal: Option<String>,
}

impl ProgramEnd {
    const UNKNOWN: Self = Self {
        exit_status: ExitStatus(1),
        signal: None,
    };

    fn from_system(status: &portable_pty::ExitStatus) -> Self {
        Self {
            exit_status: ExitStatus(i32::from_ne_bytes(status.exit_code().to_ne_bytes())),
            signal: status.signal().map(Into::into),
        }
    }
}

pub type OutputReceiver = Arc<dyn Fn(TerminalOutput) + Send + Sync>;

#[derive(Debug, Error)]
#[error("{0}")]
pub struct NotStarted(String);

pub struct PseudoTerminal {
    master: Box<dyn MasterPty + Send>,
    typed: Sender<Vec<u8>>,
    program: Option<u32>,
    started_programs: Option<StartedPrograms>,
}

impl PseudoTerminal {
    pub fn start(
        command: CommandBuilder,
        size: PaneSize,
        send_output: OutputReceiver,
    ) -> Result<Self, NotStarted> {
        let pair = native_pty_system()
            .openpty(system_size(size))
            .map_err(not_started)?;
        let child = pair.slave.spawn_command(command).map_err(not_started)?;
        drop(pair.slave);
        let screen = pair.master.try_clone_reader().map_err(not_started)?;
        let keyboard = pair.master.take_writer().map_err(not_started)?;

        let program = child.process_id();
        let last_output = read_in_background(screen, Arc::clone(&send_output));
        report_end_in_background(child, last_output, send_output);
        Ok(Self {
            master: pair.master,
            typed: write_in_background(keyboard),
            program,
            started_programs: program.and_then(programs_of),
        })
    }

    pub fn write(&self, bytes: impl Into<Vec<u8>>) {
        let _ = self.typed.send(bytes.into());
    }

    pub fn resize(&self, size: PaneSize) {
        if let Err(error) = self.master.resize(system_size(size)) {
            log::warn!("a pane could not be resized: {error}");
        }
    }

    pub const fn program(&self) -> Option<u32> {
        self.program
    }

    #[cfg(unix)]
    pub fn foreground_group(&self) -> Option<u32> {
        self.master
            .process_group_leader()
            .and_then(|group| u32::try_from(group).ok())
    }

    #[cfg(windows)]
    pub const fn foreground_group(&self) -> Option<u32> {
        None
    }

    pub fn known_programs(&self) -> Option<Vec<u32>> {
        self.started_programs.as_ref()?.known_programs()
    }

    #[cfg(unix)]
    pub fn has_running_program(&self) -> bool {
        self.foreground_group() != self.program
    }

    #[cfg(windows)]
    pub fn has_running_program(&self) -> bool {
        self.started_programs
            .as_ref()
            .is_some_and(StartedPrograms::has_more_than_shell)
    }
}

impl Drop for PseudoTerminal {
    fn drop(&mut self) {
        if let Some(programs) = &self.started_programs {
            programs.stop_all();
        }
    }
}

fn programs_of(shell: u32) -> Option<StartedPrograms> {
    StartedPrograms::of_shell(shell)
        .inspect_err(|error| log::warn!("the programs of a pane cannot be followed: {error}"))
        .ok()
}

fn not_started(error: impl std::fmt::Display) -> NotStarted {
    NotStarted(error.to_string())
}

const fn system_size(size: PaneSize) -> PtySize {
    PtySize {
        rows: size.rows,
        cols: size.columns,
        pixel_width: 0,
        pixel_height: 0,
    }
}

fn read_in_background(
    mut screen: Box<dyn Read + Send>,
    send_output: OutputReceiver,
) -> Receiver<()> {
    let (finished, last_output) = bounded(1);
    thread::spawn(move || {
        let mut buffer = vec![0; READ_BUFFER_BYTES];
        while let Ok(count @ 1..) = screen.read(&mut buffer) {
            send_output(TerminalOutput::Bytes(buffer[..count].to_vec()));
        }
        let _ = finished.send(());
    });
    last_output
}

fn write_in_background(mut keyboard: Box<dyn Write + Send>) -> Sender<Vec<u8>> {
    let (typed, waiting) = unbounded::<Vec<u8>>();
    thread::spawn(move || {
        let mut write = |bytes: Vec<u8>| keyboard.write_all(&bytes).and_then(|()| keyboard.flush());
        while waiting.recv().is_ok_and(|bytes| write(bytes).is_ok()) {}
    });
    typed
}

fn report_end_in_background(
    mut child: Box<dyn Child + Send + Sync>,
    last_output: Receiver<()>,
    send_output: OutputReceiver,
) {
    thread::spawn(move || {
        let end = child.wait().map_or(ProgramEnd::UNKNOWN, |status| {
            ProgramEnd::from_system(&status)
        });
        let _ = last_output.recv_timeout(LONGEST_WAIT_FOR_LAST_OUTPUT);
        send_output(TerminalOutput::Ended(end));
    });
}
