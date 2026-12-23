use std::collections::HashSet;
use std::io;
use std::thread;
use std::time::{Duration, Instant};

use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

const TIME_TO_LEAVE: Duration = Duration::from_millis(300);
const TIME_TO_DIE: Duration = Duration::from_millis(500);
const TIME_BETWEEN_LOOKS: Duration = Duration::from_millis(5);
const NO_SIGNAL: i32 = 0;

#[derive(Clone, Copy, Debug)]
pub struct StartedPrograms {
    shell: u32,
}

impl StartedPrograms {
    pub const fn of_shell(shell: u32) -> io::Result<Self> {
        Ok(Self { shell })
    }

    pub const fn known_programs(&self) -> Option<Vec<u32>> {
        None
    }

    pub fn stop_all(&self) {
        let programs = self.running();
        send_to_all(&programs, libc::SIGHUP);
        send_to_all(&programs, libc::SIGCONT);
        wait_until_gone(&programs, TIME_TO_LEAVE);

        let mut survivors = self.running();
        survivors.extend(programs.into_iter().filter(|program| is_alive(*program)));
        send_to_all(&survivors, libc::SIGKILL);
        wait_until_gone(&survivors, TIME_TO_DIE);
    }

    fn running(&self) -> HashSet<u32> {
        let Ok(mut system) = System::new() else {
            return HashSet::new();
        };
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing(),
        );
        system
            .processes()
            .keys()
            .copied()
            .filter(|program| self.has_started(*program, &system))
            .map(Pid::as_u32)
            .collect()
    }

    fn has_started(&self, program: Pid, system: &System) -> bool {
        let shell = Pid::from_u32(self.shell);
        let session = system
            .process(program)
            .and_then(sysinfo::Process::session_id);
        session == Some(shell) || descends_from(program, shell, system)
    }
}

fn descends_from(program: Pid, shell: Pid, system: &System) -> bool {
    let parent_of = |program: &Pid| system.process(*program).and_then(sysinfo::Process::parent);
    std::iter::successors(Some(program), parent_of)
        .take(system.processes().len())
        .any(|ancestor| ancestor == shell)
}

fn send_to_all(programs: &HashSet<u32>, signal: i32) {
    for program in programs {
        send_signal(*program, signal);
    }
}

fn send_signal(program: u32, signal: i32) -> bool {
    let Ok(program) = i32::try_from(program) else {
        return false;
    };
    unsafe { libc::kill(program, signal) == 0 }
}

fn is_alive(program: u32) -> bool {
    send_signal(program, NO_SIGNAL)
}

fn wait_until_gone(programs: &HashSet<u32>, longest_wait: Duration) {
    let give_up = Instant::now() + longest_wait;
    while programs.iter().copied().any(is_alive) && Instant::now() < give_up {
        thread::sleep(TIME_BETWEEN_LOOKS);
    }
}
