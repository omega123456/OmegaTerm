use gpui::Context;

use super::events::ApplicationEvent;
use super::state::Application;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OpenList {
    Notices,
    Layouts,
    Snapshots,
}

impl Application {
    pub const fn open_list(&self) -> Option<OpenList> {
        self.open_list
    }

    pub fn switch_list(&mut self, wanted: OpenList, cx: &mut Context<Self>) {
        if self.open_list == Some(wanted) {
            self.close_list(cx);
            return;
        }
        self.open_list = Some(wanted);
        self.give_keyboard_back(cx);
        cx.notify();
    }

    pub fn close_list(&mut self, cx: &mut Context<Self>) {
        if self.open_list == Some(OpenList::Notices) {
            self.tell_that_agents_still_wait(cx);
        }
        self.open_list = None;
        self.give_keyboard_back(cx);
        cx.notify();
    }

    pub(super) fn give_keyboard_back(&self, cx: &mut Context<Self>) {
        let Some(list) = self.open_list else {
            self.give_keyboard_to_pane(cx);
            return;
        };
        cx.emit(ApplicationEvent::KeyboardWantedInList(list));
    }
}
