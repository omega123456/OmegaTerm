use std::path::PathBuf;

use crate::contract::activity::PaneActivity;
use crate::contract::events::{Event, EventReceiver, PaneEvent};
use crate::contract::identifiers::PaneId;
use crate::contract::problems::Problem;

pub struct PaneEvents {
    pane: PaneId,
    send: EventReceiver,
    last_activity: PaneActivity,
}

impl PaneEvents {
    pub fn new(pane: PaneId, send: EventReceiver) -> Self {
        Self {
            pane,
            send,
            last_activity: PaneActivity::default(),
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

    pub fn folder_changed(&self, folder: PathBuf) {
        self.send(PaneEvent::FolderChanged(folder));
    }

    pub fn closed(&self) {
        self.send(PaneEvent::Closed);
    }
}
