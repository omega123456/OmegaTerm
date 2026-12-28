use std::path::PathBuf;

use super::BackgroundAgents;
use super::records::RunningSession;
use crate::contract::background_agents::BackgroundAgentId;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShownSession {
    pub session: String,
    pub conversation: String,
    pub folder: PathBuf,
}

#[derive(Clone, Copy, Debug)]
pub struct Viewer<'pass> {
    pub opened_for: &'pass BackgroundAgentId,
    pub title: &'pass str,
}

impl From<&RunningSession> for ShownSession {
    fn from(running: &RunningSession) -> Self {
        Self {
            session: running.id.session.clone(),
            conversation: running.conversation.clone(),
            folder: running.folder.clone(),
        }
    }
}

impl Viewer<'_> {
    fn has_login_of(&self, session: &BackgroundAgentId) -> bool {
        let opened_for = self.opened_for;
        session.agent == opened_for.agent && session.login_folder == opened_for.login_folder
    }
}

impl BackgroundAgents {
    pub fn is_list_shown_in(&self, viewer: Viewer<'_>) -> bool {
        self.catalogue
            .background_rules(&viewer.opened_for.agent)
            .is_some_and(|rules| rules.is_title_of_list(viewer.title))
    }

    pub fn session_first_shown_in(&self, viewer: Viewer<'_>) -> Option<ShownSession> {
        self.running_session(viewer.opened_for)
            .map(ShownSession::from)
    }

    pub fn session_named_by(&mut self, viewer: Viewer<'_>) -> Option<ShownSession> {
        if self.is_list_shown_in(viewer) {
            return None;
        }
        let rules = self.catalogue.background_rules(&viewer.opened_for.agent)?;
        let names = rules.names_in_title(viewer.title);
        let is_named = |name: &str| names.contains(&name);
        let mut candidates = self.running.iter().filter(|running| {
            viewer.has_login_of(&running.id) && running.name.as_deref().is_some_and(is_named)
        });
        let only = candidates.next()?;
        let has_running_namesake = candidates.next().is_some();
        if has_running_namesake || only.is_unwatched {
            return None;
        }
        let login = &only.login.folder;
        let kept = self
            .kept
            .entry(login.clone())
            .or_insert_with(|| self.records.kept_in(login, rules));
        let has_kept_namesake = kept
            .iter()
            .any(|kept| kept.session != only.id.session && is_named(&kept.name));
        (!has_kept_namesake).then(|| only.into())
    }
}
