use std::io::{self, Read as _};
use std::process::Child;
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, bounded};

use crate::terminal::programs::StartedPrograms;

const READER_NAME: &str = "program output";
const TIME_BETWEEN_LOOKS: Duration = Duration::from_millis(20);

pub fn read_in_background(running: &mut Child) -> io::Result<Receiver<String>> {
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

pub fn wait_for_end_until(give_up: Instant, running: &mut Child) {
    while matches!(running.try_wait(), Ok(None)) && Instant::now() < give_up {
        thread::sleep(TIME_BETWEEN_LOOKS);
    }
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
