use std::collections::HashMap;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use sysinfo::Pid;
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    WaitForSingleObject,
};

use super::{FollowedProgram, PaneMembers};
use crate::contract::activity::ExitStatus;
use crate::contract::agents::PaneProcesses;

pub(super) const CAN_CHANGE_COMMAND_LINE: bool = false;

const EVERY_PROGRAM: u32 = 0;
const WITHOUT_WAITING: u32 = 0;

type ChildrenByParent = HashMap<Pid, Vec<Pid>>;

pub(super) fn find(panes: &[PaneProcesses]) -> Vec<PaneMembers> {
    let must_search = panes.iter().any(|pane| pane.known_programs.is_none());
    let mut children = must_search
        .then(children_of_all_programs)
        .unwrap_or_default();
    panes
        .iter()
        .map(|pane| pane_members(pane, &mut children))
        .collect()
}

#[derive(Debug)]
struct ProgramHandle(OwnedHandle);

impl ProgramHandle {
    fn of(program: u32) -> Option<Self> {
        let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
        let handle = unsafe { OpenProcess(access, false, program) }.ok()?;
        Some(Self(unsafe { OwnedHandle::from_raw_handle(handle.0) }))
    }

    fn system_handle(&self) -> HANDLE {
        HANDLE(self.0.as_raw_handle())
    }

    fn has_ended(&self) -> bool {
        let answer = unsafe { WaitForSingleObject(self.system_handle(), WITHOUT_WAITING) };
        answer == WAIT_OBJECT_0
    }
}

impl FollowedProgram for ProgramHandle {
    fn exit_status(&self) -> Option<ExitStatus> {
        if !self.has_ended() {
            return None;
        }
        let mut exit_code = 0_u32;
        unsafe { GetExitCodeProcess(self.system_handle(), &raw mut exit_code) }.ok()?;
        Some(ExitStatus(i32::from_ne_bytes(exit_code.to_ne_bytes())))
    }
}

pub(super) fn follow(program: u32) -> Option<Box<dyn FollowedProgram>> {
    let handle = ProgramHandle::of(program)?;
    Some(Box::new(handle))
}

fn pane_members(pane: &PaneProcesses, children: &mut ChildrenByParent) -> PaneMembers {
    let shell = pane.shell.map(Pid::from_u32);
    let programs = pane.known_programs.as_ref().map_or_else(
        || descendants(shell, children),
        |programs| programs_beside(shell, programs),
    );
    PaneMembers { shell, programs }
}

fn programs_beside(shell: Option<Pid>, programs: &[u32]) -> Vec<Pid> {
    programs
        .iter()
        .copied()
        .map(Pid::from_u32)
        .filter(|program| Some(*program) != shell)
        .collect()
}

fn descendants(shell: Option<Pid>, children: &mut ChildrenByParent) -> Vec<Pid> {
    let mut found = shell
        .and_then(|shell| children.remove(&shell))
        .unwrap_or_default();
    let mut examined_count = 0;
    while let Some(program) = found.get(examined_count) {
        let own_children = children.remove(program).unwrap_or_default();
        found.extend(own_children);
        examined_count += 1;
    }
    found
}

fn children_of_all_programs() -> ChildrenByParent {
    let mut children = ChildrenByParent::new();
    for entry in program_entries() {
        children
            .entry(Pid::from_u32(entry.th32ParentProcessID))
            .or_default()
            .push(Pid::from_u32(entry.th32ProcessID));
    }
    children
}

fn program_entries() -> Vec<PROCESSENTRY32W> {
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, EVERY_PROGRAM) })
    else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    let mut entry = empty_entry();
    let mut has_entry = unsafe { Process32FirstW(snapshot, &raw mut entry) }.is_ok();
    while has_entry {
        entries.push(entry);
        has_entry = unsafe { Process32NextW(snapshot, &raw mut entry) }.is_ok();
    }
    let _ = unsafe { CloseHandle(snapshot) };
    entries
}

fn empty_entry() -> PROCESSENTRY32W {
    PROCESSENTRY32W {
        dwSize: u32::try_from(size_of::<PROCESSENTRY32W>()).unwrap_or_default(),
        ..PROCESSENTRY32W::default()
    }
}
