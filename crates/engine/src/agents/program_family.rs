use std::iter;

use super::command_line::program_name;
use super::programs::RunningProgram;

const SHELLS: [&str; 7] = ["bash", "cmd", "fish", "powershell", "pwsh", "sh", "zsh"];

pub(super) struct ProgramFamily<'programs> {
    programs: &'programs [RunningProgram],
    shell: Option<u32>,
}

impl<'programs> ProgramFamily<'programs> {
    pub(super) const fn of(programs: &'programs [RunningProgram], shell: Option<u32>) -> Self {
        Self { programs, shell }
    }

    pub(super) fn is_started_by_shell(&self, program: &'programs RunningProgram) -> bool {
        let most_ancestors = self.programs.len();
        let ancestors: Vec<&RunningProgram> =
            iter::successors(self.parent_of(program), |parent| self.parent_of(parent))
                .take(most_ancestors)
                .collect();
        let oldest = ancestors.last().copied().unwrap_or(program);
        let has_known_start = oldest.parent.is_none() || oldest.parent == self.shell;
        has_known_start && !ancestors.into_iter().any(is_waiting_shell)
    }

    fn parent_of(&self, program: &RunningProgram) -> Option<&'programs RunningProgram> {
        let parent = program.parent?;
        self.programs.iter().find(|other| other.id == parent)
    }
}

fn is_waiting_shell(program: &RunningProgram) -> bool {
    let has_no_task = program.arguments.len() <= 1;
    has_no_task && SHELLS.contains(&program_name(&program.name).as_str())
}
