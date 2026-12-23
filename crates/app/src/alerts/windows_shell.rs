use std::cell::Cell;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt as _;
use std::os::windows::process::CommandExt as _;
use std::path::{self, Path};
use std::process::Command;
use std::ptr;

use futures::channel::oneshot::channel;
use gpui::{App, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::HWND;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Shell::{
    ASSOCF_NOTRUNCATE, ASSOCSTR_EXECUTABLE, AssocQueryStringW, ITaskbarList3, ShellExecuteW,
    TaskbarList,
};
use windows::Win32::UI::WindowsAndMessaging::{CreateIcon, DestroyIcon, HICON, SW_SHOWNORMAL};
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

use crate::application::link_opening::LinkOpening;
use crate::application::system_link::PermissionAnswer;

use super::badge_picture::{PICTURE_SIDE, blue_green_red_alpha};
use super::permission::NotificationPermission;
use super::sound::Tune;

pub const NOTIFICATION_SETTINGS_ADDRESS: &str = "ms-settings:notifications";
const PLAIN_TEXT_EDITOR: &str = "notepad.exe";
const FILE_EXPLORER: &str = "explorer.exe";
const PROGRAM_THAT_ASKS_FOR_AN_APP: &str = "openwith.exe";
const LONGEST_PROGRAM_PATH: usize = 1024;
const LAST_FAILURE_CODE: usize = 32;
const COLOUR_PLANES: u8 = 1;
const BITS_PER_PIXEL: u8 = 32;
const PIXELS_PER_MASK_BYTE: usize = 8;

#[derive(Default)]
pub struct Player;

#[derive(Default)]
pub struct Badge {
    shown_count: Cell<usize>,
}

struct OverlayIcon(HICON);

pub fn look_up_permission() -> PermissionAnswer {
    let (send_answer, answer) = channel();
    let _ = send_answer.send(NotificationPermission::DecidedByWindows);
    answer
}

pub fn ask_for_permission() -> PermissionAnswer {
    look_up_permission()
}

impl Player {
    pub fn play(&self, tune: Tune) {
        let sound = PCWSTR(tune.wave_file().as_ptr().cast());
        let has_started =
            unsafe { PlaySoundW(sound, None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
        if !has_started.as_bool() {
            log::warn!("the alert sound did not play");
        }
    }
}

impl OverlayIcon {
    fn with_count(count: usize) -> windows::core::Result<Self> {
        let picture = blue_green_red_alpha(count);
        let mask = [0_u8; PICTURE_SIDE * PICTURE_SIDE / PIXELS_PER_MASK_BYTE];
        let side = i32::try_from(PICTURE_SIDE)?;
        let icon = unsafe {
            CreateIcon(
                None,
                side,
                side,
                COLOUR_PLANES,
                BITS_PER_PIXEL,
                mask.as_ptr(),
                picture.as_ptr(),
            )
        }?;
        Ok(Self(icon))
    }
}

impl Drop for OverlayIcon {
    fn drop(&mut self) {
        let _ = unsafe { DestroyIcon(self.0) };
    }
}

impl Badge {
    pub fn show(&self, count: usize, window: &Window) {
        if self.shown_count.replace(count) == count {
            return;
        }
        if let Err(problem) = show_overlay(count, window) {
            log::warn!("the taskbar did not take the count: {problem}");
        }
    }
}

fn show_overlay(count: usize, window: &Window) -> windows::core::Result<()> {
    let Some(window) = system_window(window) else {
        return Ok(());
    };
    let taskbar: ITaskbarList3 =
        unsafe { CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER) }?;
    if count == 0 {
        return unsafe { taskbar.SetOverlayIcon(window, HICON::default(), PCWSTR::null()) };
    }
    let icon = OverlayIcon::with_count(count)?;
    let description = HSTRING::from(format!("{count} unread notifications"));
    unsafe { taskbar.SetOverlayIcon(window, icon.0, &description) }
}

fn system_window(window: &Window) -> Option<HWND> {
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return None;
    };
    Some(HWND(ptr::with_exposed_provenance_mut(
        handle.hwnd.get().cast_unsigned(),
    )))
}

pub fn open_in_editor(file: &Path) {
    let has_opened = has_default_app(file) && open_with_default_app(file);
    if has_opened {
        return;
    }
    if let Err(problem) = Command::new(PLAIN_TEXT_EDITOR).arg(file).spawn() {
        log::warn!("the plain text editor did not start: {problem}");
    }
}

fn has_default_app(file: &Path) -> bool {
    let Some(ending) = file.extension() else {
        return false;
    };
    let ending = HSTRING::from(format!(".{}", ending.to_string_lossy()));
    let mut program = [0_u16; LONGEST_PROGRAM_PATH];
    let mut length = u32::try_from(program.len()).unwrap_or_default();
    let answer = unsafe {
        AssocQueryStringW(
            ASSOCF_NOTRUNCATE,
            ASSOCSTR_EXECUTABLE,
            &ending,
            w!("open"),
            Some(PWSTR(program.as_mut_ptr())),
            &raw mut length,
        )
    };
    let program = String::from_utf16_lossy(&program).to_lowercase();
    let program = program.trim_end_matches('\0');
    answer.is_ok() && !program.ends_with(PROGRAM_THAT_ASKS_FOR_AN_APP)
}

pub fn open_link(opening: LinkOpening, cx: &App) {
    cx.background_executor()
        .spawn(async move { carry_out(&opening) })
        .detach();
}

fn carry_out(opening: &LinkOpening) {
    match opening {
        LinkOpening::OpenAddress(address) => {
            if !open_with_default_app(address) {
                log::warn!("an address could not be opened");
            }
        }
        LinkOpening::OpenFile(file) => {
            if !open_with_default_app(file) {
                show_in_folder(file);
            }
        }
        LinkOpening::ShowInFolder(file) => show_in_folder(file),
    }
}

fn show_in_folder(file: &Path) {
    let file = path::absolute(file).unwrap_or_else(|_| file.into());
    let mut explorer = Command::new(FILE_EXPLORER);
    explorer.raw_arg(format!("/select,\"{}\"", file.display()));
    if let Err(problem) = explorer.spawn() {
        log::warn!("the file explorer did not start: {problem}");
    }
}

fn open_with_default_app(target: impl AsRef<OsStr>) -> bool {
    let target: Vec<u16> = target.as_ref().encode_wide().chain([0]).collect();
    let answer = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(target.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    answer.0.addr() > LAST_FAILURE_CODE
}
