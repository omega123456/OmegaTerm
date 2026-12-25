use std::time::SystemTime;

use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::notices::{Notice, NoticeEvent, NoticeKind};
use omegaterm_engine::elapsed::elapsed_text;

const PART_SEPARATOR: &str = " · ";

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

    fn shows(self, notice: &Notice) -> bool {
        match self {
            Self::All => true,
            Self::Unread => !notice.is_read,
            Self::Failed => notice.kind == NoticeKind::Failed,
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct NoticeList {
    newest_first: Vec<Notice>,
}

impl NoticeList {
    #[must_use]
    pub fn after(&self, event: &NoticeEvent) -> Self {
        match event {
            NoticeEvent::Created(notice) => self.with(notice),
            NoticeEvent::Read(pane) => self.with_read(|notice| notice.pane == *pane),
            NoticeEvent::AllRead => self.with_read(|_| true),
            NoticeEvent::Removed(pane) => self.keeping(|notice| notice.pane != *pane),
        }
    }

    fn with(&self, notice: &Notice) -> Self {
        let others = self.keeping(|other| other.pane != notice.pane);
        Self {
            newest_first: [vec![notice.clone()], others.newest_first].concat(),
        }
    }

    fn with_read(&self, is_meant: impl Fn(&Notice) -> bool) -> Self {
        let read = |notice: &Notice| Notice {
            is_read: notice.is_read || is_meant(notice),
            ..notice.clone()
        };
        Self {
            newest_first: self.newest_first.iter().map(read).collect(),
        }
    }

    #[must_use]
    pub fn keeping(&self, is_kept: impl Fn(&Notice) -> bool) -> Self {
        let kept = self.newest_first.iter().filter(|notice| is_kept(notice));
        Self {
            newest_first: kept.cloned().collect(),
        }
    }

    pub fn shown_by(&self, filter: NoticeFilter) -> impl Iterator<Item = &Notice> {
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

    pub fn is_empty(&self) -> bool {
        self.newest_first.is_empty()
    }
}

pub fn headline(notice: &Notice) -> String {
    let what_happened = match notice.kind {
        NoticeKind::NeedsYou => "needs an answer",
        NoticeKind::Failed => "has stopped with an error",
        NoticeKind::Done => "has finished",
        NoticeKind::MayBeWaiting => "may be waiting for you",
    };
    format!("{} {what_happened}", notice.agent.name)
}

pub fn place_text(notice: &Notice) -> String {
    [
        Some(notice.place.tab_name.clone()),
        notice.place.project.clone(),
        notice.place.branch.clone(),
    ]
    .into_iter()
    .flatten()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(PART_SEPARATOR)
}

pub fn place_and_time_text(notice: &Notice) -> String {
    let age = SystemTime::now()
        .duration_since(notice.created)
        .unwrap_or_default();
    let place = place_text(notice);
    let time = elapsed_text(age);
    if place.is_empty() {
        return time;
    }
    format!("{place}{PART_SEPARATOR}{time}")
}
