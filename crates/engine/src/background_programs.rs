use std::io::{self, Read};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, RecvTimeoutError, TryRecvError, at, bounded, select_biased};

use crate::terminal::programs::StartedPrograms;

const READER_NAME: &str = "program output";
const TIME_BETWEEN_LOOKS: Duration = Duration::from_millis(20);
const LONGEST_ANSWER_BYTES: u64 = 16 * 1024 * 1024;

pub struct BackgroundQuestion<'question> {
    pub program: Command,
    pub patience: Duration,
    pub stop: &'question Receiver<()>,
}

impl BackgroundQuestion<'_> {
    pub fn answer(mut self) -> io::Result<String> {
        if is_stopped(self.stop) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        self.program
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        start_in_its_own_session(&mut self.program);
        let running = self.program.spawn()?;
        self.answer_of(running)
    }

    fn answer_of(&self, mut running: Child) -> io::Result<String> {
        let programs = match StartedPrograms::of_shell(running.id()) {
            Ok(programs) => programs,
            Err(error) => {
                stop_with_its_programs(running, None);
                return Err(error);
            }
        };
        let answer = self.answer_in_time(&mut running);
        let has_ended = matches!(running.try_wait(), Ok(Some(_)));
        let is_finished = answer.is_ok() && has_ended;
        if !is_finished {
            stop_with_its_programs(running, Some(programs));
        }
        answer
    }

    fn answer_in_time(&self, running: &mut Child) -> io::Result<String> {
        let give_up = Instant::now() + self.patience;
        let output = output_of(running)?;
        let read_answer = in_background(move || short_text_of(output))?;
        let answer = select_biased! {
            recv(self.stop) -> _ => Err(io::ErrorKind::Interrupted),
            recv(read_answer) -> answer => answer.map_err(|_| io::ErrorKind::InvalidData),
            recv(at(give_up)) -> _ => Err(io::ErrorKind::TimedOut),
        }?;
        self.wait_for_end_until(give_up, running);
        Ok(answer)
    }

    fn wait_for_end_until(&self, give_up: Instant, running: &mut Child) {
        let mut is_waiting = is_running(running);
        while is_waiting {
            let stop = self.stop.recv_timeout(TIME_BETWEEN_LOOKS);
            let may_go_on = stop == Err(RecvTimeoutError::Timeout) && Instant::now() < give_up;
            is_waiting = may_go_on && is_running(running);
        }
    }
}

pub fn is_stopped(stop: &Receiver<()>) -> bool {
    stop.try_recv() != Err(TryRecvError::Empty)
}

pub fn read_in_background(running: &mut Child) -> io::Result<Receiver<String>> {
    let output = output_of(running)?;
    in_background(move || text_of(output))
}

fn output_of(running: &mut Child) -> io::Result<ChildStdout> {
    let output = running.stdout.take();
    output.ok_or_else(|| io::ErrorKind::BrokenPipe.into())
}

fn in_background(
    read: impl FnOnce() -> Option<String> + Send + 'static,
) -> io::Result<Receiver<String>> {
    let (send_text, text) = bounded(1);
    thread::Builder::new()
        .name(READER_NAME.into())
        .spawn(move || read().map(|text| send_text.send(text)))?;
    Ok(text)
}

fn text_of(mut output: impl Read) -> Option<String> {
    let mut bytes = Vec::new();
    output.read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

fn short_text_of(output: ChildStdout) -> Option<String> {
    let mut start_of_output = output.take(LONGEST_ANSWER_BYTES);
    let text = text_of(&mut start_of_output)?;
    let is_whole = start_of_output.limit() > 0;
    is_whole.then_some(text)
}

fn is_running(program: &mut Child) -> bool {
    matches!(program.try_wait(), Ok(None))
}

pub fn stop_with_its_programs(mut running: Child, programs: Option<StartedPrograms>) {
    if let Some(programs) = programs {
        stop_while_noting_the_end_of(&mut running, &programs);
    }
    let _ = running.kill();
    let _ = running.wait();
}

fn stop_while_noting_the_end_of(running: &mut Child, programs: &StartedPrograms) {
    thread::scope(|scope| {
        let stopping = scope.spawn(|| programs.stop_all());
        while !stopping.is_finished() {
            let _ = running.try_wait();
            thread::sleep(TIME_BETWEEN_LOOKS);
        }
    });
}

#[cfg(unix)]
fn start_in_its_own_session(program: &mut Command) {
    use std::os::unix::process::CommandExt as _;

    const REFUSED: libc::pid_t = -1;
    let start_session = || match unsafe { libc::setsid() } {
        REFUSED => Err(io::Error::last_os_error()),
        _ => Ok(()),
    };
    unsafe { program.pre_exec(start_session) };
}

#[cfg(windows)]
const fn start_in_its_own_session(_program: &mut Command) {}
