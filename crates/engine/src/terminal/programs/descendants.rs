use sysinfo::{Pid, System};

pub(super) fn descends_from(program: Pid, shell: Pid, system: &System) -> bool {
    let parent_of = |program: &Pid| system.process(*program).and_then(sysinfo::Process::parent);
    std::iter::successors(Some(program), parent_of)
        .take(system.processes().len())
        .any(|ancestor| ancestor == shell)
}
