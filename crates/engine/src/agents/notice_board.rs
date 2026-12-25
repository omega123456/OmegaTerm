use std::collections::HashMap;

use crate::contract::identifiers::PaneId;
use crate::contract::notices::{CommandNotice, Notice, NoticeEvent, NoticeRequest};

#[derive(Debug, Default)]
pub(super) struct NoticeBoard {
    unread_by_pane: HashMap<PaneId, bool>,
}

impl NoticeBoard {
    pub(super) fn add(&mut self, notice: Notice) -> NoticeEvent {
        self.unread_by_pane.insert(notice.pane, !notice.is_read);
        NoticeEvent::Created(notice)
    }

    pub(super) fn add_command(&mut self, notice: CommandNotice) -> NoticeEvent {
        self.unread_by_pane.insert(notice.pane, true);
        NoticeEvent::CommandEnded(notice)
    }

    pub(super) fn remove(&mut self, pane: PaneId) -> Option<NoticeEvent> {
        self.unread_by_pane
            .remove(&pane)
            .map(|_| NoticeEvent::Removed(pane))
    }

    pub(super) fn mark_read(&mut self, pane: PaneId) -> Option<NoticeEvent> {
        let is_unread = self.unread_by_pane.get_mut(&pane)?;
        std::mem::take(is_unread).then_some(NoticeEvent::Read(pane))
    }

    pub(super) fn answer(&mut self, request: NoticeRequest) -> Option<NoticeEvent> {
        match request {
            NoticeRequest::MarkRead(pane) => self.mark_read(pane),
            NoticeRequest::MarkAllRead => self.mark_all_read(),
        }
    }

    fn mark_all_read(&mut self) -> Option<NoticeEvent> {
        let has_unread = self.unread_by_pane.values().any(|is_unread| *is_unread);
        self.unread_by_pane
            .values_mut()
            .for_each(|is_unread| *is_unread = false);
        has_unread.then_some(NoticeEvent::AllRead)
    }
}
