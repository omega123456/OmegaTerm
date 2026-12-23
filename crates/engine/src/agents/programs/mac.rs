use std::collections::HashMap;
use std::ptr;

use sysinfo::Pid;

use super::{FollowedProgram, PaneMembers};
use crate::contract::agents::PaneProcesses;

pub(super) const CAN_CHANGE_COMMAND_LINE: bool = true;

const ROOM_FOR_NEW_PROGRAMS: usize = 64;

pub(super) fn find(panes: &[PaneProcesses]) -> Vec<PaneMembers> {
    let mut members_by_group: HashMap<Pid, Vec<Pid>> = panes
        .iter()
        .filter_map(|pane| pane.foreground_group)
        .map(|group| (Pid::from_u32(group), Vec::new()))
        .collect();
    for program in all_programs() {
        if let Some(members) = members_by_group.get_mut(&group_of(program)) {
            members.push(program);
        }
    }
    panes
        .iter()
        .map(|pane| PaneMembers {
            shell: pane.shell.map(Pid::from_u32),
            programs: foreground_programs(pane, &members_by_group),
        })
        .collect()
}

pub(super) const fn follow(_program: u32) -> Option<Box<dyn FollowedProgram>> {
    None
}

fn foreground_programs(
    pane: &PaneProcesses,
    members_by_group: &HashMap<Pid, Vec<Pid>>,
) -> Vec<Pid> {
    let Some(leader) = pane.foreground_group.map(Pid::from_u32) else {
        return Vec::new();
    };
    let mut programs = members_by_group.get(&leader).cloned().unwrap_or_default();
    programs.sort_by_key(|program| (*program != leader, *program));
    programs
}

fn all_programs() -> Vec<Pid> {
    let Ok(expected_count) = usize::try_from(unsafe { libc::proc_listallpids(ptr::null_mut(), 0) })
    else {
        return Vec::new();
    };
    let mut programs: Vec<libc::pid_t> = vec![0; expected_count + ROOM_FOR_NEW_PROGRAMS];
    let Ok(buffer_size) = libc::c_int::try_from(size_of_val(programs.as_slice())) else {
        return Vec::new();
    };
    let found = unsafe { libc::proc_listallpids(programs.as_mut_ptr().cast(), buffer_size) };
    programs.truncate(usize::try_from(found).unwrap_or_default());
    programs.into_iter().filter_map(to_pid).collect()
}

fn to_pid(program: libc::pid_t) -> Option<Pid> {
    u32::try_from(program).ok().map(Pid::from_u32)
}

fn group_of(program: Pid) -> Pid {
    let unknown_group = Pid::from_u32(0);
    let Ok(program) = libc::pid_t::try_from(program.as_u32()) else {
        return unknown_group;
    };
    to_pid(unsafe { libc::getpgid(program) }).unwrap_or(unknown_group)
}
