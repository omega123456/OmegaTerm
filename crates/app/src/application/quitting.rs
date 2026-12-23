use std::time::Duration;

use gpui::Context;
use omegaterm_engine::contract::requests::Request;

use super::events::ApplicationEvent;
use super::state::Application;

const LONGEST_WAIT_FOR_PROGRAMS: Duration = Duration::from_secs(5);

impl Application {
    pub(super) fn quit_now(&mut self, cx: &mut Context<Self>) {
        self.is_quitting = true;
        self.request(Request::StopAllPanes);
        let give_up = cx.background_executor().timer(LONGEST_WAIT_FOR_PROGRAMS);
        cx.spawn(async move |application, cx| {
            give_up.await;
            let _ = application.update(cx, Self::finish_quitting);
        })
        .detach();
    }

    pub(super) fn finish_quitting(&mut self, cx: &mut Context<Self>) {
        self.release_engine();
        cx.emit(ApplicationEvent::ReadyToQuit);
    }

    pub fn release_engine(&mut self) {
        self.engine = None;
    }
}
