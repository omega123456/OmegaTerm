use std::time::Duration;

use gpui::Context;
use omegaterm_engine::contract::requests::Request;

use super::events::ApplicationEvent;
use super::state::Application;

const LONGEST_WAIT_FOR_PROGRAMS: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Departure {
    Quit,
    Restart,
}

impl Departure {
    const fn event(self) -> ApplicationEvent {
        match self {
            Self::Quit => ApplicationEvent::ReadyToQuit,
            Self::Restart => ApplicationEvent::ReadyToRestart,
        }
    }
}

impl Application {
    pub(super) fn quit_now(&mut self, cx: &mut Context<Self>) {
        self.leave(Departure::Quit, cx);
    }

    pub(super) fn restart_now(&mut self, cx: &mut Context<Self>) {
        self.leave(Departure::Restart, cx);
    }

    pub(super) const fn is_leaving(&self) -> bool {
        self.departure.is_some()
    }

    fn leave(&mut self, departure: Departure, cx: &mut Context<Self>) {
        self.departure = Some(departure);
        self.request(Request::StopAllPanes);
        if self.worktrees.is_cleaning_up() {
            return;
        }
        let give_up = cx.background_executor().timer(LONGEST_WAIT_FOR_PROGRAMS);
        cx.spawn(async move |application, cx| {
            give_up.await;
            let _ = application.update(cx, Self::finish_quitting);
        })
        .detach();
    }

    pub(super) fn finish_quitting(&mut self, cx: &mut Context<Self>) {
        self.release_engine();
        if let Some(departure) = self.departure {
            cx.emit(departure.event());
        }
    }

    pub fn release_engine(&mut self) {
        self.engine = None;
    }
}
