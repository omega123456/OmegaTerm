use std::io::{self, BufRead, BufReader, Read};
use std::sync::Arc;
use std::thread;

use crossbeam_channel::Receiver;
use windows::Win32::Foundation::{
    CloseHandle, ERROR_IO_PENDING, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, LocalFree,
};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, PIPE_ACCESS_DUPLEX, ReadFile, WriteFile,
};
use windows::Win32::System::IO::{GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows::Win32::System::Threading::CreateEventW;
use windows::core::{HRESULT, HSTRING, PCWSTR, w};

use super::adapter::LinkReceiver;
use super::power_shell::receive_line;
use super::secret::new_secret;

const BUFFER_BYTES: u32 = 65_536;
const ONE_CONNECTION: u32 = 1;
const USUAL_WAITING_TIME: u32 = 0;
const ONLY_THE_CURRENT_PERSON: PCWSTR = w!("D:P(A;;GA;;;OW)");

pub fn serve(requests: Receiver<String>, receive: LinkReceiver) -> io::Result<String> {
    let secret = new_secret().map_err(io::Error::other)?;
    let name = format!("omegaterm-{secret}");
    let pipe = Arc::new(PrivatePipe::create(&name)?);
    thread::spawn(move || {
        if let Err(error) = pipe.connect() {
            log::warn!("PowerShell did not open its link: {error}");
            return;
        }
        let writing_pipe = Arc::clone(&pipe);
        thread::spawn(move || send_requests(&writing_pipe, &requests));
        for line in BufReader::new(PipeReader(pipe))
            .lines()
            .map_while(Result::ok)
        {
            receive_line(&line, &receive);
        }
    });
    Ok(name)
}

fn send_requests(pipe: &PrivatePipe, requests: &Receiver<String>) {
    let send = |request: String| pipe.write_all(format!("{request}\n").as_bytes());
    while requests.recv().is_ok_and(|request| send(request).is_ok()) {}
}

struct PipeReader(Arc<PrivatePipe>);

impl Read for PipeReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.0.read(buffer)
    }
}

struct PrivatePipe(OwnedHandle);

impl PrivatePipe {
    fn create(name: &str) -> io::Result<Self> {
        let access = AccessRules::for_current_person()?;
        let security = SECURITY_ATTRIBUTES {
            nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap_or_default(),
            lpSecurityDescriptor: access.0.0,
            bInheritHandle: false.into(),
        };
        let path = HSTRING::from(format!(r"\\.\pipe\{name}"));
        let pipe = unsafe {
            CreateNamedPipeW(
                &path,
                PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE | FILE_FLAG_OVERLAPPED,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                ONE_CONNECTION,
                BUFFER_BYTES,
                BUFFER_BYTES,
                USUAL_WAITING_TIME,
                Some(&raw const security),
            )
        };
        if pipe.is_invalid() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self(OwnedHandle(pipe)))
    }

    fn connect(&self) -> io::Result<()> {
        self.finish(|operation| {
            let connected = unsafe { ConnectNamedPipe(self.0.0, Some(operation)) };
            connected.or_else(|error| ignore(error, HRESULT::from(ERROR_PIPE_CONNECTED)))
        })?;
        Ok(())
    }

    fn read(&self, buffer: &mut [u8]) -> io::Result<usize> {
        self.finish(|operation| unsafe { ReadFile(self.0.0, Some(buffer), None, Some(operation)) })
    }

    fn write_all(&self, bytes: &[u8]) -> io::Result<()> {
        let mut written = 0;
        while written < bytes.len() {
            written += self.finish(|operation| unsafe {
                WriteFile(self.0.0, Some(&bytes[written..]), None, Some(operation))
            })?;
        }
        Ok(())
    }

    fn finish(
        &self,
        start: impl FnOnce(*mut OVERLAPPED) -> windows::core::Result<()>,
    ) -> io::Result<usize> {
        let finished = OwnedHandle(unsafe { CreateEventW(None, true, false, PCWSTR::null()) }?);
        let mut operation = OVERLAPPED {
            hEvent: finished.0,
            ..OVERLAPPED::default()
        };
        start(&raw mut operation)
            .or_else(|error| ignore(error, HRESULT::from(ERROR_IO_PENDING)))?;
        let mut count = 0;
        unsafe { GetOverlappedResult(self.0.0, &raw const operation, &raw mut count, true) }?;
        usize::try_from(count).map_err(io::Error::other)
    }
}

fn ignore(error: windows::core::Error, expected: HRESULT) -> windows::core::Result<()> {
    if error.code() == expected {
        return Ok(());
    }
    Err(error)
}

struct AccessRules(PSECURITY_DESCRIPTOR);

impl AccessRules {
    fn for_current_person() -> io::Result<Self> {
        let mut rules = PSECURITY_DESCRIPTOR::default();
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                ONLY_THE_CURRENT_PERSON,
                SDDL_REVISION_1,
                &raw mut rules,
                None,
            )
        }?;
        Ok(Self(rules))
    }
}

impl Drop for AccessRules {
    fn drop(&mut self) {
        unsafe { LocalFree(Some(HLOCAL(self.0.0))) };
    }
}

struct OwnedHandle(HANDLE);

unsafe impl Send for OwnedHandle {}
unsafe impl Sync for OwnedHandle {}

impl Drop for OwnedHandle {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
