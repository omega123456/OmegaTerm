use std::io;

use sysinfo::{Pid, Process, ProcessRefreshKind, ProcessesToUpdate, System};
use windows::Win32::Foundation::{APPMODEL_ERROR_NO_PACKAGE, CloseHandle, ERROR_MORE_DATA, HANDLE};
use windows::Win32::Storage::Packaging::Appx::GetPackageFullName;
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectBasicProcessIdList,
    JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject,
    TerminateJobObject,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_ACCESS_RIGHTS, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA,
    PROCESS_TERMINATE, TerminateProcess,
};
use windows::core::PCWSTR;

use super::descendants::descends_from;

const STOPPED_BY_OMEGATERM: u32 = 1;
const MOST_LISTED_PROGRAMS: usize = 256;

#[repr(C)]
struct ProgramList {
    assigned: u32,
    listed: u32,
    programs: [usize; MOST_LISTED_PROGRAMS],
}

impl ProgramList {
    const EMPTY: Self = Self {
        assigned: 0,
        listed: 0,
        programs: [0; MOST_LISTED_PROGRAMS],
    };

    fn into_programs(self) -> Vec<Pid> {
        let listed = usize::try_from(self.listed).unwrap_or_default();
        self.programs
            .into_iter()
            .take(listed)
            .map(Pid::from)
            .collect()
    }
}

#[derive(Debug)]
pub struct StartedPrograms {
    job: OwnedHandle,
    shell: Pid,
    can_leave_job: bool,
}

impl StartedPrograms {
    pub fn of_shell(shell: u32) -> io::Result<Self> {
        let job = OwnedHandle(unsafe { CreateJobObjectW(None, PCWSTR::null()) }?);
        end_programs_with_job(&job)?;
        let access = PROCESS_SET_QUOTA | PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION;
        let program = opened(shell, access)?;
        unsafe { AssignProcessToJobObject(job.0, program.0) }?;
        Ok(Self {
            job,
            shell: Pid::from_u32(shell),
            can_leave_job: is_packaged_app(&program),
        })
    }

    pub fn known_programs(&self) -> Option<Vec<u32>> {
        if self.can_leave_job {
            return None;
        }
        let programs = self.in_job()?;
        Some(programs.into_iter().map(Pid::as_u32).collect())
    }

    pub fn has_more_than_shell(&self) -> bool {
        let programs = self.running();
        let Ok(mut system) = System::new() else {
            return false;
        };
        system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&programs),
            true,
            ProcessRefreshKind::nothing(),
        );
        programs
            .iter()
            .filter_map(|program| system.process(*program))
            .any(|program| !self.is_part_of_shell(program))
    }

    fn is_part_of_shell(&self, program: &Process) -> bool {
        let is_started_by_launcher = program.parent() == Some(self.shell);
        program.pid() == self.shell || is_started_by_launcher
    }

    fn running(&self) -> Vec<Pid> {
        let mut programs = self.in_job().unwrap_or_default();
        programs.extend(self.outside_job());
        programs
    }

    fn outside_job(&self) -> Vec<Pid> {
        if !self.can_leave_job {
            return Vec::new();
        }
        let Ok(mut system) = System::new() else {
            return Vec::new();
        };
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing(),
        );
        let in_job = self.in_job().unwrap_or_default();
        let shell_started = system.process(self.shell).map_or(0, Process::start_time);
        system
            .processes()
            .values()
            .filter(|program| program.start_time() >= shell_started)
            .map(Process::pid)
            .filter(|program| !in_job.contains(program))
            .filter(|program| descends_from(*program, self.shell, &system))
            .collect()
    }

    fn in_job(&self) -> Option<Vec<Pid>> {
        let mut list = ProgramList::EMPTY;
        let size = u32::try_from(size_of_val(&list)).unwrap_or_default();
        let result = unsafe {
            QueryInformationJobObject(
                Some(self.job.0),
                JobObjectBasicProcessIdList,
                (&raw mut list).cast(),
                size,
                None,
            )
        };
        match result {
            Err(error) if !has_more_programs(&error) => {
                log::warn!("the programs of a pane could not be listed: {error}");
                None
            }
            _ => Some(list.into_programs()),
        }
    }

    pub fn stop_all(&self) {
        let programs_outside_job = self.outside_job();
        if let Err(error) = unsafe { TerminateJobObject(self.job.0, STOPPED_BY_OMEGATERM) } {
            log::warn!("the programs of a pane could not be stopped: {error}");
        }
        programs_outside_job.into_iter().for_each(stop);
    }
}

fn opened(program: u32, access: PROCESS_ACCESS_RIGHTS) -> windows::core::Result<OwnedHandle> {
    let handle = unsafe { OpenProcess(access, false, program) }?;
    Ok(OwnedHandle(handle))
}

fn is_packaged_app(program: &OwnedHandle) -> bool {
    let mut name_length = 0;
    let answer = unsafe { GetPackageFullName(program.0, &raw mut name_length, None) };
    answer != APPMODEL_ERROR_NO_PACKAGE
}

fn stop(program: Pid) {
    let Ok(program) = opened(program.as_u32(), PROCESS_TERMINATE) else {
        return;
    };
    if let Err(error) = unsafe { TerminateProcess(program.0, STOPPED_BY_OMEGATERM) } {
        log::warn!("a program of a pane could not be stopped: {error}");
    }
}

fn has_more_programs(error: &windows::core::Error) -> bool {
    error.code() == ERROR_MORE_DATA.to_hresult()
}

fn end_programs_with_job(job: &OwnedHandle) -> io::Result<()> {
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    let size = u32::try_from(size_of_val(&limits)).unwrap_or_default();
    unsafe {
        SetInformationJobObject(
            job.0,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size,
        )
    }?;
    Ok(())
}

#[derive(Debug)]
struct OwnedHandle(HANDLE);

unsafe impl Send for OwnedHandle {}
unsafe impl Sync for OwnedHandle {}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
