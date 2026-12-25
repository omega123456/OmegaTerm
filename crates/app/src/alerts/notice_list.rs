use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::notices::{NoticeEvent, NoticeKind};

use super::shown_notice::ShownNotice;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum NoticeFilter {
    #[default]
    All,
    Unread,
    Failed,
}

impl NoticeFilter {
    pub const ALL: [Self; 3] = [Self::All, Self::Unread, Self::Failed];

    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Unread => "Unread",
            Self::Failed => "Failed",
        }
    }

    fn shows(self, notice: &ShownNotice) -> bool {
        match self {
            Self::All => true,
            Self::Unread => !notice.is_read,
            Self::Failed => notice.kind == NoticeKind::Failed,
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct NoticeList {
    newest_first: Vec<ShownNotice>,
}

impl NoticeList {
    #[must_use]
    pub fn after(&self, event: &NoticeEvent) -> Self {
        match event {
            NoticeEvent::Created(notice) => self.with(notice.into()),
            NoticeEvent::CommandEnded(notice) => self.with(notice.into()),
            NoticeEvent::Read(pane) => self.with_read(|notice| notice.pane == *pane),
            NoticeEvent::AllRead => self.with_read(|_| true),
            NoticeEvent::Removed(pane) => self.keeping(|notice| notice.pane != *pane),
        }
    }

    fn with(&self, notice: ShownNotice) -> Self {
        let others = self.keeping(|other| other.pane != notice.pane);
        Self {
            newest_first: [vec![notice], others.newest_first].concat(),
        }
    }

    fn with_read(&self, is_meant: impl Fn(&ShownNotice) -> bool) -> Self {
        let read = |notice: &ShownNotice| ShownNotice {
            is_read: notice.is_read || is_meant(notice),
            ..notice.clone()
        };
        Self {
            newest_first: self.newest_first.iter().map(read).collect(),
        }
    }

    #[must_use]
    pub fn keeping(&self, is_kept: impl Fn(&ShownNotice) -> bool) -> Self {
        let kept = self.newest_first.iter().filter(|notice| is_kept(notice));
        Self {
            newest_first: kept.cloned().collect(),
        }
    }

    pub fn shown_by(&self, filter: NoticeFilter) -> impl Iterator<Item = &ShownNotice> {
        self.newest_first
            .iter()
            .filter(move |notice| filter.shows(notice))
    }

    pub fn unread_count(&self) -> usize {
        self.shown_by(NoticeFilter::Unread).count()
    }

    pub fn first_unread_pane(&self) -> Option<PaneId> {
        self.shown_by(NoticeFilter::Unread)
            .next()
            .map(|notice| notice.pane)
    }

    pub fn has_command(&self) -> bool {
        self.newest_first.iter().any(ShownNotice::is_about_command)
    }

    pub fn is_empty(&self) -> bool {
        self.newest_first.is_empty()
    }
}
