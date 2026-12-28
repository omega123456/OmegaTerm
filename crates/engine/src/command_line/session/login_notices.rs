use std::path::{Path, PathBuf};

use super::PaneSession;
use super::connections::{Connection, EndOfShell};
use super::levels::ShellLevel;
use crate::command_line::prompt::short_folder_elsewhere;
use crate::contract::events::PaneEvent;
use crate::contract::remote::{LoginNotice, ServerName, ShownFolder};
use crate::shells::remote::connection::{AnnouncedShell, FurtherShell};

impl ShellLevel {
    fn server_of_login(&self) -> Option<ServerName> {
        let server = self.identity.location.server_name()?;
        (!self.identity.is_switched_user).then_some(server)
    }

    fn has_missed_its_folder(&self, folder: &Path) -> bool {
        let has_wanted_folder = !self.start_folder.as_os_str().is_empty();
        let has_wanted_another = has_wanted_folder && self.start_folder != self.facts.home;
        has_wanted_another && folder == self.facts.home
    }

    fn shown_start_folder(&self) -> ShownFolder {
        let folder = short_folder_elsewhere(&self.start_folder, &self.facts.home);
        ShownFolder::new(&folder)
    }
}

impl PaneSession {
    fn change_login_notice(&mut self, notice: Option<LoginNotice>) {
        if notice == self.login_notice {
            return;
        }
        self.login_notice.clone_from(&notice);
        self.events.send(PaneEvent::LoginNoticeChanged(notice));
    }

    pub(super) fn forget_login_notice(&mut self) {
        self.change_login_notice(None);
    }

    pub(super) fn note_beginning_login(&mut self, shell: &FurtherShell) {
        if let FurtherShell::OnServer(server) = shell {
            self.change_login_notice(Some(LoginNotice::Connecting(server.name.clone())));
        }
    }

    pub(super) fn note_first_prompt(&mut self, folder: &Path) {
        let level = self.levels.current();
        if level.has_been_ready() {
            return;
        }
        let Some(server) = level.server_of_login() else {
            return;
        };
        let has_missed_its_folder = level.has_missed_its_folder(folder);
        let notice = has_missed_its_folder.then(|| LoginNotice::FolderNotFound {
            server,
            folder: level.shown_start_folder(),
        });
        self.change_login_notice(notice);
    }

    pub(super) fn note_ended_login(&mut self, end: &EndOfShell) {
        if let FurtherShell::OnServer(server) = end.connection.shell() {
            self.change_login_notice(self.notice_after(end, &server.name));
        }
    }

    fn notice_after(&self, end: &EndOfShell, server: &ServerName) -> Option<LoginNotice> {
        if !end.ended.was_lost() {
            return None;
        }
        if end.was_shell_ready() {
            return Some(LoginNotice::Lost(server.clone()));
        }
        let is_interrupted = self.is_interrupted_since_the_beginning_of(&end.connection);
        (!is_interrupted).then(|| LoginNotice::Failed(server.clone()))
    }

    fn is_interrupted_since_the_beginning_of(&self, connection: &Connection) -> bool {
        let last_control_c = self.facts.last_control_c;
        last_control_c.is_some_and(|pressed| pressed >= connection.began())
    }

    pub(super) fn is_above_the_shell_that_logs_in(&self) -> bool {
        self.repeated_login.is_some() && self.levels.current().lies_above_another_shell()
    }

    pub(super) fn take_folder_for(&mut self, announced: &AnnouncedShell) -> Option<PathBuf> {
        let level = self.levels.current();
        let FurtherShell::OnServer(server) = &announced.shell else {
            return None;
        };
        if level.lies_above_another_shell() {
            return None;
        }
        let submitted = level.stage.submitted_text();
        let login = self
            .repeated_login
            .take_if(|login| submitted == Some(login.command.as_str()))?;
        login.folder.filter(|_| login.server == server.name)
    }
}
