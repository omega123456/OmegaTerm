use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use futures::channel::oneshot::channel;
use gpui::{App, SystemNotification, Window};
use jiff::civil::{DateTime, datetime};
use omegaterm_app::alerts::permission::NotificationPermission;
use omegaterm_app::alerts::sound::Tune;
use omegaterm_app::application::link_opening::LinkOpening;
use omegaterm_app::application::system_link::{PermissionAnswer, SystemLink};

pub const NOW: DateTime = datetime(2026, 12, 25, 14, 20, 0, 0);

#[derive(Clone)]
pub struct ScriptedSystem(Rc<SystemRecord>);

#[derive(Default)]
struct SystemRecord {
    permission: Cell<NotificationPermission>,
    answer_when_asked: Cell<NotificationPermission>,
    questions: Cell<usize>,
    notifications: RefCell<Vec<SystemNotification>>,
    dismissed: RefCell<Vec<String>>,
    unread_count: Cell<usize>,
    tunes: RefCell<Vec<Tune>>,
    edited_files: RefCell<Vec<PathBuf>>,
    opened_links: RefCell<Vec<LinkOpening>>,
    has_opened_settings: Cell<bool>,
}

impl ScriptedSystem {
    pub fn with_permission(permission: NotificationPermission) -> Self {
        let record = SystemRecord::default();
        record.permission.set(permission);
        Self(Rc::new(record))
    }

    pub fn change_permission(&self, permission: NotificationPermission) {
        self.0.permission.set(permission);
    }

    pub fn answer_the_question_with(&self, permission: NotificationPermission) {
        self.0.answer_when_asked.set(permission);
    }

    pub fn questions(&self) -> usize {
        self.0.questions.get()
    }

    pub fn notifications(&self) -> Vec<SystemNotification> {
        self.0.notifications.borrow().clone()
    }

    pub fn dismissed(&self) -> Vec<String> {
        self.0.dismissed.borrow().clone()
    }

    pub fn unread_count(&self) -> usize {
        self.0.unread_count.get()
    }

    pub fn tunes(&self) -> Vec<Tune> {
        self.0.tunes.borrow().clone()
    }

    pub fn edited_files(&self) -> Vec<PathBuf> {
        self.0.edited_files.borrow().clone()
    }

    pub fn opened_links(&self) -> Vec<LinkOpening> {
        self.0.opened_links.borrow().clone()
    }

    pub fn has_opened_settings(&self) -> bool {
        self.0.has_opened_settings.get()
    }
}

fn answer_with(permission: NotificationPermission) -> PermissionAnswer {
    let (send_answer, answer) = channel();
    send_answer.send(permission).unwrap();
    answer
}

impl SystemLink for ScriptedSystem {
    fn look_up_permission(&self) -> PermissionAnswer {
        answer_with(self.0.permission.get())
    }

    fn ask_for_permission(&self) -> PermissionAnswer {
        self.0.questions.update(|questions| questions + 1);
        self.0.permission.set(self.0.answer_when_asked.get());
        self.look_up_permission()
    }

    fn open_notification_settings(&self, _cx: &App) {
        self.0.has_opened_settings.set(true);
    }

    fn show_notification(&self, notification: SystemNotification, _cx: &App) {
        self.0.notifications.borrow_mut().push(notification);
    }

    fn dismiss_notification(&self, tag: &str, _cx: &App) {
        self.0.dismissed.borrow_mut().push(tag.into());
    }

    fn show_unread_count(&self, count: usize, _window: &Window) {
        self.0.unread_count.set(count);
    }

    fn play(&self, tune: Tune) {
        self.0.tunes.borrow_mut().push(tune);
    }

    fn open_link(&self, opening: LinkOpening, _cx: &App) {
        self.0.opened_links.borrow_mut().push(opening);
    }

    fn open_in_editor(&self, file: &Path) {
        self.0.edited_files.borrow_mut().push(file.into());
    }

    fn local_time(&self) -> DateTime {
        NOW
    }
}
