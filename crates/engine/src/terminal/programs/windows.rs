use std::io;
use std::sync::atomic::{AtomicU32, Ordering};

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_BASIC_ACCOUNTING_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectBasicAccountingInformation, JobObjectExtendedLimitInformation,
    QueryInformationJobObject, SetInformationJobObject, TerminateJobObject,
};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_SET_QUOTA, PROCESS_TERMINATE};
use windows::core::PCWSTR;

const STOPPED_BY_OMEGATERM: u32 = 1;

#[derive(Debug)]
pub struct StartedPrograms {
    job: OwnedHandle,
    fewest_programs: AtomicU32,
}

impl StartedPrograms {
    pub fn of_shell(shell: u32) -> io::Result<Self> {
        let job = OwnedHandle(unsafe { CreateJobObjectW(None, PCWSTR::null()) }?);
        end_programs_with_job(&job)?;
        let access = PROCESS_SET_QUOTA | PROCESS_TERMINATE;
        let shell = OwnedHandle(unsafe { OpenProcess(access, false, shell) }?);
        unsafe { AssignProcessToJobObject(job.0, shell.0) }?;
        Ok(Self {
            job,
            fewest_programs: AtomicU32::new(u32::MAX),
        })
    }

    pub fn has_more_than_shell(&self) -> bool {
        let programs = self.count();
        let fewest_before = self.fewest_programs.fetch_min(programs, Ordering::Relaxed);
        programs > fewest_before.min(programs)
    }

    fn count(&self) -> u32 {
        let mut details = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
        let size = u32::try_from(size_of_val(&details)).unwrap_or_default();
        let result = unsafe {
            QueryInformationJobObject(
                Some(self.job.0),
                JobObjectBasicAccountingInformation,
                (&raw mut details).cast(),
                size,
                None,
            )
        };
        result.map_or(0, |()| details.ActiveProcesses)
    }

    pub fn stop_all(&self) {
        if let Err(error) = unsafe { TerminateJobObject(self.job.0, STOPPED_BY_OMEGATERM) } {
            log::warn!("the programs of a pane could not be stopped: {error}");
        }
    }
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
