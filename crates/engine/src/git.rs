use std::io::{self, Read as _};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::LazyLock;
use std::thread;
use std::time::Duration;

use crossbeam_channel::{Receiver, bounded};

const GIT: &str = "git";
const READER_NAME: &str = "git output";

static HAS_DEVELOPER_TOOLS: LazyLock<bool> = LazyLock::new(finds_developer_tools);

pub struct GitCall<'call> {
    pub folder: &'call Path,
    pub arguments: &'call [&'call str],
    pub patience: Duration,
}

impl GitCall<'_> {
    pub fn output(&self) -> Option<String> {
        if !*HAS_DEVELOPER_TOOLS {
            return None;
        }
        self.output_of(Command::new(GIT))
    }

    pub fn output_of(&self, mut program: Command) -> Option<String> {
        program
            .arg("-C")
            .arg(self.folder)
            .args(self.arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        hide_window(&mut program);
        let mut running = program.spawn().ok()?;
        let output = self.output_in_time(&mut running);
        if output.is_none() {
            let _ = running.kill();
        }
        let has_succeeded = running.wait().is_ok_and(|status| status.success());
        output.filter(|_| has_succeeded)
    }

    fn output_in_time(&self, running: &mut Child) -> Option<String> {
        let output = read_in_background(running).ok()?;
        output.recv_timeout(self.patience).ok()
    }
}

fn read_in_background(running: &mut Child) -> io::Result<Receiver<String>> {
    let (send_output, output) = bounded(1);
    let mut stdout = running.stdout.take().ok_or(io::ErrorKind::BrokenPipe)?;
    thread::Builder::new()
        .name(READER_NAME.into())
        .spawn(move || {
            let mut bytes = Vec::new();
            let is_read = stdout.read_to_end(&mut bytes).is_ok();
            is_read.then(|| send_output.send(String::from_utf8_lossy(&bytes).into_owned()))
        })?;
    Ok(output)
}

#[cfg(target_os = "macos")]
fn finds_developer_tools() -> bool {
    let mut question = Command::new("/usr/bin/xcode-select");
    question
        .arg("-p")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    question.status().is_ok_and(|status| status.success())
}

#[cfg(not(target_os = "macos"))]
const fn finds_developer_tools() -> bool {
    true
}

#[cfg(windows)]
fn hide_window(command: &mut Command) {
    use std::os::windows::process::CommandExt;

    use windows::Win32::System::Threading::CREATE_NO_WINDOW;

    command.creation_flags(CREATE_NO_WINDOW.0);
}

#[cfg(unix)]
const fn hide_window(_command: &mut Command) {}
