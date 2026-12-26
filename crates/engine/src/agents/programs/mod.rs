#[cfg(target_os = "macos")]
#[path = "mac.rs"]
mod pane_members;

#[cfg(windows)]
#[path = "windows.rs"]
mod pane_members;

use std::ffi::OsStr;
use std::fmt::Debug;
use std::iter;

use sysinfo::{Pid, Process, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use super::login::Variables;
use crate::contract::activity::ExitStatus;
use crate::contract::agents::PaneProcesses;
use crate::shells::program_environment::read_environment;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RunningProgram {
    pub id: u32,
    pub name: String,
    pub arguments: Vec<String>,
    pub parent: Option<u32>,
    pub started: u64,
}

pub trait ProgramSource: Send {
    fn programs_in(&mut self, panes: &[PaneProcesses]) -> Vec<Vec<RunningProgram>>;

    fn follow(&self, program: u32) -> Option<Box<dyn FollowedProgram>>;

    fn variables_of(&self, program: u32) -> Option<Variables>;

    fn second_of_start(&self, program: u32) -> Option<u64>;
}

pub trait FollowedProgram: Debug + Send {
    fn exit_status(&self) -> Option<ExitStatus>;
}

const MOST_PROGRAMS_ABOVE: usize = 32;

pub fn programs_above(program: u32) -> Vec<RunningProgram> {
    let Ok(mut system) = System::new() else {
        return Vec::new();
    };
    let mut read = |program: Pid| {
        system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[program]),
            false,
            ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always),
        );
        system.process(program).map(RunningProgram::from)
    };
    let first = read(Pid::from_u32(program));
    iter::successors(first, |program| read(Pid::from_u32(program.parent?)))
        .skip(1)
        .take(MOST_PROGRAMS_ABOVE)
        .collect()
}

pub struct SystemPrograms {
    system: System,
    members_before: Vec<Pid>,
}

impl SystemPrograms {
    pub fn new() -> Result<Self, sysinfo::Error> {
        Ok(Self {
            system: System::new()?,
            members_before: Vec::new(),
        })
    }

    fn read_command_lines(&mut self, members: &[Pid]) {
        if !self.must_read_again(members) {
            return;
        }
        let with_ended_members = [members, &self.members_before].concat();
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&with_ended_members),
            true,
            ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always),
        );
        self.members_before = members.to_vec();
    }

    fn must_read_again(&self, members: &[Pid]) -> bool {
        let is_unknown = |member: &Pid| self.system.process(*member).is_none();
        pane_members::CAN_CHANGE_COMMAND_LINE || members.iter().any(is_unknown)
    }

    fn programs_of(&self, members: &PaneMembers) -> Vec<RunningProgram> {
        let shell_started = members
            .shell
            .and_then(|shell| self.system.process(shell))
            .map_or(0, Process::start_time);
        members
            .programs
            .iter()
            .filter_map(|member| self.system.process(*member))
            .filter(|process| process.start_time() >= shell_started)
            .map(RunningProgram::from)
            .collect()
    }
}

impl ProgramSource for SystemPrograms {
    fn programs_in(&mut self, panes: &[PaneProcesses]) -> Vec<Vec<RunningProgram>> {
        let members = pane_members::find(panes);
        let all_members: Vec<Pid> = members.iter().flat_map(PaneMembers::all).collect();
        self.read_command_lines(&all_members);
        members
            .iter()
            .map(|members| self.programs_of(members))
            .collect()
    }

    fn follow(&self, program: u32) -> Option<Box<dyn FollowedProgram>> {
        pane_members::follow(program)
    }

    fn variables_of(&self, program: u32) -> Option<Variables> {
        read_environment(program)
    }

    fn second_of_start(&self, program: u32) -> Option<u64> {
        let program = Pid::from_u32(program);
        let mut system = System::new().ok()?;
        system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[program]),
            true,
            ProcessRefreshKind::nothing(),
        );
        system.process(program).map(Process::start_time)
    }
}

struct PaneMembers {
    shell: Option<Pid>,
    programs: Vec<Pid>,
}

impl PaneMembers {
    fn all(&self) -> impl Iterator<Item = Pid> {
        self.shell.into_iter().chain(self.programs.iter().copied())
    }
}

impl From<&Process> for RunningProgram {
    fn from(process: &Process) -> Self {
        let to_text = |text: &OsStr| text.to_string_lossy().into_owned();
        Self {
            id: process.pid().as_u32(),
            name: to_text(process.name()),
            arguments: process
                .cmd()
                .iter()
                .map(|argument| to_text(argument))
                .collect(),
            parent: process.parent().map(Pid::as_u32),
            started: process.start_time(),
        }
    }
}
