use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use gpui::{Context, Task};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::worktrees::{
    RepositoryPlace, WantedWorktree, WorktreeOverview, WorktreeProblem, WorktreeRequest,
};
use omegaterm_engine::workspace::split_tree::{Edge, Neighbour};

use crate::application::changing::NO_ROOM_NOTE;
use crate::application::events::ApplicationEvent;
use crate::application::state::Application;

use super::name_answer::{NameAnswer, NameStep};
use super::opening::ReadyWorktree;

const TIME_FOR_A_USUAL_REPOSITORY: Duration = Duration::from_secs(4);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorktreeSpot {
    Tab,
    Beside(Edge),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WorktreeSource {
    pub pane: PaneId,
    pub spot: WorktreeSpot,
}

pub struct WorktreeWish {
    source: WorktreeSource,
    place: RepositoryPlace,
}

pub struct WorktreeToMake {
    pub source: WorktreeSource,
    pub overview: Arc<WorktreeOverview>,
    pub stage: MakingStage,
}

pub enum MakingStage {
    Choosing,
    Creating(Creation),
    Failed(WorktreeProblem),
}

pub struct Creation {
    pub name: String,
    pub is_taking_long: bool,
    _waiting: Task<()>,
}

impl WorktreeToMake {
    fn renew(&mut self, overview: Arc<WorktreeOverview>) {
        if self.overview.place == overview.place {
            self.overview = overview;
        }
    }

    fn is_creating(&self, wanted: &WantedWorktree) -> bool {
        match &self.stage {
            MakingStage::Creating(creation) => creation.name == wanted.name,
            MakingStage::Choosing | MakingStage::Failed(_) => false,
        }
    }
}

impl Application {
    pub const fn worktree_to_make(&self) -> Option<&WorktreeToMake> {
        self.worktrees.to_make.as_ref()
    }

    pub fn want_worktree(&mut self, source: WorktreeSource, cx: &mut Context<Self>) {
        let Some(place) = self.repository_of(source.pane).cloned() else {
            return;
        };
        if !self.has_room_for(source) {
            self.show_note(NO_ROOM_NOTE, cx);
            return;
        }
        self.worktrees.wish = Some(WorktreeWish {
            source,
            place: place.clone(),
        });
        self.request(Request::Worktrees(WorktreeRequest::ReadOverview(place)));
    }

    fn has_room_for(&self, source: WorktreeSource) -> bool {
        match source.spot {
            WorktreeSpot::Tab => true,
            WorktreeSpot::Beside(edge) => self.has_room_beside(Neighbour {
                pane: source.pane,
                edge,
            }),
        }
    }

    pub(super) fn use_worktree_overview(
        &mut self,
        overview: Arc<WorktreeOverview>,
        cx: &mut Context<Self>,
    ) {
        if let Some(to_make) = &mut self.worktrees.to_make {
            to_make.renew(overview);
            cx.notify();
            return;
        }
        let wish = self
            .worktrees
            .wish
            .take_if(|wish| wish.place == overview.place);
        let Some(wish) = wish.filter(|_| self.question.is_none()) else {
            return;
        };
        self.worktrees.to_make = Some(WorktreeToMake {
            source: wish.source,
            overview,
            stage: MakingStage::Choosing,
        });
        cx.emit(ApplicationEvent::WorktreeNameWanted);
        cx.notify();
    }

    pub(super) fn forget_worktree_wish_for(&mut self, place: &RepositoryPlace) -> bool {
        let wish = self.worktrees.wish.take_if(|wish| wish.place == *place);
        wish.is_some()
    }

    pub fn answer_to_worktree_name(&self, name: &str) -> Option<NameAnswer> {
        let to_make = self.worktree_to_make()?;
        Some(NameAnswer::to(name, &to_make.overview, self))
    }

    pub fn choose_worktree_name(&mut self, name: &str, cx: &mut Context<Self>) {
        let is_creating = self
            .worktree_to_make()
            .is_some_and(|to_make| matches!(to_make.stage, MakingStage::Creating(_)));
        let Some(answer) = self.answer_to_worktree_name(name).filter(|_| !is_creating) else {
            return;
        };
        match answer.step {
            NameStep::Refused => {}
            NameStep::Make => self.make_worktree(name.trim(), cx),
            NameStep::Show(pane) => {
                self.finish_worktree_dialog(cx);
                self.focus_pane(pane, cx);
            }
            NameStep::Open(folder) => {
                self.open_and_finish(&folder, cx);
            }
        }
    }

    fn make_worktree(&mut self, name: &str, cx: &mut Context<Self>) {
        let waiting = note_when_it_takes_long(cx);
        let Some(to_make) = &mut self.worktrees.to_make else {
            return;
        };
        to_make.stage = MakingStage::Creating(Creation {
            name: name.into(),
            is_taking_long: false,
            _waiting: waiting,
        });
        let wanted = WantedWorktree {
            pane: to_make.source.pane,
            place: to_make.overview.place.clone(),
            name: name.into(),
        };
        self.request(Request::Worktrees(WorktreeRequest::Create(wanted)));
        cx.notify();
    }

    fn note_long_creation(&mut self, cx: &mut Context<Self>) {
        let to_make = self.worktrees.to_make.as_mut();
        if let Some(MakingStage::Creating(creation)) = to_make.map(|to_make| &mut to_make.stage) {
            creation.is_taking_long = true;
            cx.notify();
        }
    }

    pub fn forget_worktree_problem(&mut self, cx: &mut Context<Self>) {
        let Some(to_make) = &mut self.worktrees.to_make else {
            return;
        };
        if matches!(to_make.stage, MakingStage::Failed(_)) {
            to_make.stage = MakingStage::Choosing;
        }
        cx.notify();
    }

    pub fn stop_making_worktree(&mut self, cx: &mut Context<Self>) {
        self.forget_worktree_to_make();
        self.give_keyboard_back(cx);
        cx.notify();
    }

    pub(in crate::application) fn forget_worktree_to_make(&mut self) {
        self.worktrees.wish = None;
        let stopped = self.worktrees.to_make.take();
        if stopped.is_some_and(|stopped| matches!(stopped.stage, MakingStage::Creating(_))) {
            self.request(Request::Worktrees(WorktreeRequest::StopCreating));
        }
    }

    fn finish_worktree_dialog(&mut self, cx: &mut Context<Self>) -> Option<WorktreeToMake> {
        cx.emit(ApplicationEvent::WorktreeDialogDone);
        self.worktrees.to_make.take()
    }

    pub(super) fn is_making_worktree(&self, wanted: &WantedWorktree) -> bool {
        self.worktree_to_make()
            .is_some_and(|to_make| to_make.is_creating(wanted))
    }

    pub(super) fn open_and_finish(&mut self, folder: &Path, cx: &mut Context<Self>) {
        let Some(to_make) = self.finish_worktree_dialog(cx) else {
            return;
        };
        let ready = ReadyWorktree {
            source: to_make.source,
            made_from: &to_make.overview.place.folder,
            folder,
        };
        self.open_worktree(&ready, cx);
    }

    pub(super) fn note_worktree_problem(
        &mut self,
        problem: WorktreeProblem,
        cx: &mut Context<Self>,
    ) {
        let Some(to_make) = &mut self.worktrees.to_make else {
            return;
        };
        to_make.stage = MakingStage::Failed(problem);
        let place = to_make.overview.place.clone();
        self.request(Request::Worktrees(WorktreeRequest::ReadOverview(place)));
        cx.notify();
    }
}

fn note_when_it_takes_long(cx: &Context<Application>) -> Task<()> {
    let time_is_up = cx.background_executor().timer(TIME_FOR_A_USUAL_REPOSITORY);
    cx.spawn(async move |application, cx| {
        time_is_up.await;
        let _ = application.update(cx, Application::note_long_creation);
    })
}
