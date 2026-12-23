use std::path::PathBuf;

use crate::contract::activity::PaneActivity;
use crate::contract::events::{Event, EventReceiver, PaneEvent};
use crate::contract::identifiers::PaneId;
use crate::contract::problems::Problem;
use crate::contract::remote::{ServerName, ShownFolder};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ShownPlace {
    pub server: Option<ServerName>,
    pub folder: Option<ShownFolder>,
    pub project: Option<String>,
    pub branch: Option<String>,
}

impl ShownPlace {
    fn changes_since(self, before: &Self) -> Vec<PaneEvent> {
        let server = (self.server != before.server).then(|| PaneEvent::ServerChanged(self.server));
        let folder =
            (self.folder != before.folder).then(|| PaneEvent::ShownFolderChanged(self.folder));
        let project =
            (self.project != before.project).then(|| PaneEvent::ProjectChanged(self.project));
        let branch = (self.branch != before.branch).then(|| PaneEvent::BranchChanged(self.branch));
        [server, folder, project, branch]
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
