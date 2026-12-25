use std::path::Path;

use gpui::{App, SystemNotification, Window};
use jiff::ZonedDateTime;
use jiff::civil::DateTime;

use crate::application::link_opening::LinkOpening;
use crate::application::system_link::{PermissionAnswer, SystemLink};

#[cfg(target_os = "macos")]
use super::mac as system;
use super::sound::Tune;
#[cfg(windows)]
use super::windows_shell as system;

#[derive(Default)]
pub struct ThisComputer {
    player: system::Player,
    badge: system::Badge,
}

impl SystemLink for ThisComputer {
    fn look_up_permission(&self) -> PermissionAnswer {
        system::look_up_permission()
    }

    fn ask_for_permission(&self) -> PermissionAnswer {
        system::ask_for_permission()
    }

    fn open_notification_settings(&self, cx: &App) {
        cx.open_url(system::NOTIFICATION_SETTINGS_ADDRESS);
    }

    fn show_notification(&self, notification: SystemNotification, cx: &App) {
        cx.show_system_notification(notification);
    }

    fn dismiss_notification(&self, tag: &str, cx: &App) {
        cx.dismiss_system_notification(tag).detach();
    }

    fn show_unread_count(&self, count: usize, window: &Window) {
        self.badge.show(count, window);
    }

    fn play(&self, tune: Tune) {
        self.player.play(tune);
    }

    fn open_link(&self, opening: LinkOpening, cx: &App) {
        system::open_link(opening, cx);
    }

    fn open_in_editor(&self, file: &Path) {
        system::open_in_editor(file);
    }

    fn local_time(&self) -> DateTime {
        ZonedDateTime::now().datetime()
    }
}
