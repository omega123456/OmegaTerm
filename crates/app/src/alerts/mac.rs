use std::cell::{Cell, RefCell};
use std::path::Path;
use std::process::Command;
use std::ptr::NonNull;

use block2::RcBlock;
use futures::channel::oneshot::{Sender, channel};
use gpui::{App, Window};
use objc2::rc::Retained;
use objc2::runtime::Bool;
use objc2::{AnyThread as _, MainThreadMarker};
use objc2_app_kit::{NSApplication, NSSound, NSWorkspace};
use objc2_foundation::{NSBundle, NSData, NSError, NSString, NSURL};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNAuthorizationStatus, UNNotificationSettings, UNUserNotificationCenter,
};
use url::Url;

use crate::application::link_opening::LinkOpening;
use crate::application::system_link::PermissionAnswer;

use super::permission::NotificationPermission;
use super::sound::Tune;

pub const NOTIFICATION_SETTINGS_ADDRESS: &str =
    "x-apple.systempreferences:com.apple.Notifications-Settings.extension?id=com.omegaterm.app";
const OPENING_PROGRAM: &str = "/usr/bin/open";
const WITH_THE_PLAIN_TEXT_EDITOR: &str = "-t";

#[derive(Default)]
pub struct Player {
    playing: RefCell<Option<Retained<NSSound>>>,
}

#[derive(Default)]
pub struct Badge;

pub fn look_up_permission() -> PermissionAnswer {
    let (send_answer, answer) = channel();
    let Some(center) = notification_center() else {
        let _ = send_answer.send(NotificationPermission::NotInstalled);
        return answer;
    };
    tell_permission(&center, send_answer);
    answer
}

pub fn ask_for_permission() -> PermissionAnswer {
    let (send_answer, answer) = channel();
    let Some(center) = notification_center() else {
        let _ = send_answer.send(NotificationPermission::NotInstalled);
        return answer;
    };
    let send_answer = Cell::new(Some(send_answer));
    let look_up_result = RcBlock::new(move |_: Bool, error: *mut NSError| {
        note_failed_question(error);
        let answered_center = UNUserNotificationCenter::currentNotificationCenter();
        send_answer
            .take()
            .into_iter()
            .for_each(|send_answer| tell_permission(&answered_center, send_answer));
    });
    center.requestAuthorizationWithOptions_completionHandler(
        UNAuthorizationOptions::Alert
            | UNAuthorizationOptions::Sound
            | UNAuthorizationOptions::Badge,
        &look_up_result,
    );
    answer
}

fn notification_center() -> Option<Retained<UNUserNotificationCenter>> {
    let is_installed_app = NSBundle::mainBundle().bundleIdentifier().is_some();
    is_installed_app.then(UNUserNotificationCenter::currentNotificationCenter)
}

fn tell_permission(center: &UNUserNotificationCenter, send_answer: Sender<NotificationPermission>) {
    let send_answer = Cell::new(Some(send_answer));
    let receive = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
        let status = unsafe { settings.as_ref() }.authorizationStatus();
        let answer = permission_behind(status);
        let _ = send_answer.take().map(|sender| sender.send(answer));
    });
    center.getNotificationSettingsWithCompletionHandler(&receive);
}

fn permission_behind(status: UNAuthorizationStatus) -> NotificationPermission {
    match status {
        UNAuthorizationStatus::NotDetermined => NotificationPermission::NotAsked,
        UNAuthorizationStatus::Denied => NotificationPermission::Denied,
        _ => NotificationPermission::Allowed,
    }
}

fn note_failed_question(error: *mut NSError) {
    if let Some(error) = unsafe { error.as_ref() } {
        let reason = error.localizedDescription();
        log::warn!("macOS did not ask about notifications: {reason}");
    }
}

impl Player {
    pub fn play(&self, tune: Tune) {
        let data = NSData::with_bytes(tune.wave_file());
        let sound = NSSound::initWithData(NSSound::alloc(), &data);
        if let Some(sound) = &sound {
            sound.play();
        }
        self.playing.replace(sound);
    }
}

impl Badge {
    pub fn show(&self, count: usize, _window: &Window) {
        let Some(main_thread) = MainThreadMarker::new() else {
            return;
        };
        let label = (count > 0).then(|| NSString::from_str(&count.to_string()));
        NSApplication::sharedApplication(main_thread)
            .dockTile()
            .setBadgeLabel(label.as_deref());
    }
}

pub fn open_in_editor(file: &Path) {
    let address = NSURL::fileURLWithPath(&NSString::from_str(&file.to_string_lossy()));
    let workspace = NSWorkspace::sharedWorkspace();
    let has_default_app = workspace.URLForApplicationToOpenURL(&address).is_some();
    if has_default_app && workspace.openURL(&address) {
        return;
    }
    let opening = Command::new(OPENING_PROGRAM)
        .arg(WITH_THE_PLAIN_TEXT_EDITOR)
        .arg(file)
        .status();
    if let Err(problem) = opening {
        log::warn!("the plain text editor did not start: {problem}");
    }
}

pub fn open_link(opening: LinkOpening, cx: &App) {
    match opening {
        LinkOpening::OpenAddress(address) => open_address(&address, cx),
        LinkOpening::OpenFile(file) => cx.open_with_system(&file),
        LinkOpening::ShowInFolder(file) => cx.reveal_path(&file),
    }
}

fn open_address(address: &str, cx: &App) {
    match Url::parse(address) {
        Ok(address) => cx.open_url(address.as_str()),
        Err(_) => log::warn!("an address could not be opened"),
    }
}
