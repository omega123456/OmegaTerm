use std::path::Path;

use futures::channel::oneshot::Receiver;
use gpui::{App, SystemNotification, Window};
use jiff::civil::DateTime;

use crate::alerts::permission::NotificationPermission;
use crate::alerts::sound::Tune;

use super::link_opening::LinkOpening;

pub type PermissionAnswer = Receiver<NotificationPermission>;

pub trait SystemLink {
    fn look_up_permission(&self) -> PermissionAnswer;
    fn ask_for_permission(&self) -> PermissionAnswer;
    fn open_notification_settings(&self, cx: &App);
    fn show_notification(&self, notification: SystemNotification, cx: &App);
    fn dismiss_notification(&self, tag: &str, cx: &App);
    fn show_unread_count(&self, count: usize, window: &Window);
    fn play(&self, tune: Tune);
    fn open_link(&self, opening: LinkOpening, cx: &App);
    fn open_in_editor(&self, file: &Path);
    fn local_time(&self) -> DateTime;
}
