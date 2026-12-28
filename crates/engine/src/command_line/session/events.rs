use std::path::PathBuf;

use crate::contract::activity::PaneActivity;
use crate::contract::events::{Event, EventReceiver, PaneEvent};
use crate::contract::identifiers::PaneId;
use crate::contract::problems::Problem;
use crate::contract::remote::{ServerName, ServerSplit, ShownFolder};
use crate::contract::worktrees::{RefusedRepository, RepositoryPlace};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ShownPlace {
    pub server: Option<ServerName>,
    pub split: Option<ServerSplit>,
    pub folder: Option<ShownFolder>,
    pub repository: Option<RepositoryPlace>,
    pub refusal: Option<RefusedRepository>,
    pub project: Option<String>,
    pub branch: Option<String>,
}

impl ShownPlace {
    fn changes_since(self, before: &Self) -> Vec<PaneEvent> {
        let has_new_server = self.server != before.server;
        let has_new_split = self.split != before.split;
        let has_new_folder = self.folder != before.folder;
        let has_new_repository = self.repository != before.repository;
        let has_new_refusal = self.refusal != before.refusal;
        let has_new_project = self.project != before.project;
        let has_new_branch = self.branch != before.branch;
        let server = has_new_server.then_some(PaneEvent::ServerChanged(self.server));
        let split = has_new_split.then_some(PaneEvent::ServerSplitChanged(self.split));
        let folder = has_new_folder.then_some(PaneEvent::ShownFolderChanged(self.folder));
        let repository =
            has_new_repository.then_some(PaneEvent::RepositoryChanged(self.repository));
        let refusal = has_new_refusal.then_some(PaneEvent::RepositoryRefused(self.refusal));
        let project = has_new_project.then_some(PaneEvent::ProjectChanged(self.project));
        let branch = has_new_branch.then_some(PaneEvent::BranchChanged(self.branch));
        [server, split, folder, repository, refusal, project, branch]
            .into_iter()
            .flatten()
            .collect()
    }
}

pub struct PaneEvents {
    pane: PaneId,
    send: EventReceiver,
    last_activity: PaneActivity,
    last_place: ShownPlace,
}

impl PaneEvents {
    pub fn new(pane: PaneId, send: EventReceiver) -> Self {
        Self {
            pane,
            send,
            last_activity: PaneActivity::default(),
            last_place: ShownPlace::default(),
        }
    }

    pub fn send(&self, event: PaneEvent) {
        (self.send)(Event::Pane {
            pane: self.pane,
            event,
        });
    }

    pub fn report_problem(&self, problem: Problem) {
        (self.send)(Event::ProblemFound(problem));
    }

    pub fn activity_changed(&mut self, activity: &PaneActivity) {
        if *activity == self.last_activity {
            return;
        }
        self.last_activity = activity.clone();
        self.send(PaneEvent::ActivityChanged(activity.clone()));
    }

    pub fn place_changed(&mut self, place: ShownPlace) {
        let before = std::mem::replace(&mut self.last_place, place.clone());
        for change in place.changes_since(&before) {
            self.send(change);
        }
    }

    pub fn folder_changed(&self, folder: PathBuf) {
        self.send(PaneEvent::FolderChanged(folder));
    }

    pub fn closed(&self) {
        self.send(PaneEvent::Closed);
    }
}
