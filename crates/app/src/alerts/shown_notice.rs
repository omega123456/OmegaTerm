use std::sync::Arc;
use std::time::{Duration, SystemTime};

use omegaterm_engine::contract::activity::ExitStatus;
use omegaterm_engine::contract::agents::{AgentDescription, PanePlace};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::notices::{CommandNotice, Notice, NoticeKind};
use omegaterm_engine::elapsed::elapsed_text;

const PART_SEPARATOR: &str = " · ";
const UNNAMED_COMMAND: &str = "The command";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EndedCommand {
    pub program: Option<String>,
    pub exit_status: Option<ExitStatus>,
    pub duration: Duration,
}

impl EndedCommand {
    fn headline(&self) -> String {
        let program = self.program.as_deref().unwrap_or(UNNAMED_COMMAND);
        let what_happened = match self.exit_status {
            None => "has ended",
            Some(ExitStatus::SUCCESS) => "has finished",
            Some(_) => "has failed",
        };
        format!(
            "{program} {what_happened} after {}",
            elapsed_text(self.duration)
        )
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NoticeSubject {
    Agent(Arc<AgentDescription>),
    Command(EndedCommand),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShownNotice {
    pub pane: PaneId,
    pub kind: NoticeKind,
    pub subject: NoticeSubject,
    pub place: PanePlace,
    pub created: SystemTime,
    pub is_read: bool,
}

impl From<&Notice> for ShownNotice {
    fn from(notice: &Notice) -> Self {
        Self {
            pane: notice.pane,
            kind: notice.kind,
            subject: NoticeSubject::Agent(Arc::clone(&notice.agent)),
            place: notice.place.clone(),
            created: notice.created,
            is_read: notice.is_read,
        }
    }
}

impl From<&CommandNotice> for ShownNotice {
    fn from(notice: &CommandNotice) -> Self {
        Self {
            pane: notice.pane,
            kind: notice.kind(),
            subject: NoticeSubject::Command(EndedCommand {
                program: notice.program.clone(),
                exit_status: notice.exit_status,
                duration: notice.duration,
            }),
            place: notice.place.clone(),
            created: notice.created,
            is_read: false,
        }
    }
}

impl ShownNotice {
    pub const fn is_about_command(&self) -> bool {
        matches!(self.subject, NoticeSubject::Command(_))
    }

    pub fn headline(&self) -> String {
        match &self.subject {
            NoticeSubject::Agent(agent) => {
                format!("{} {}", agent.name, what_agent_did(self.kind))
            }
            NoticeSubject::Command(command) => command.headline(),
        }
    }

    pub fn place_text(&self) -> String {
        [
            Some(self.place.tab_name.clone()),
            self.place.project.clone(),
            self.place.branch.clone(),
        ]
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(PART_SEPARATOR)
    }

    pub fn place_and_time_text(&self) -> String {
        let age = SystemTime::now()
            .duration_since(self.created)
            .unwrap_or_default();
        let place = self.place_text();
        let time = elapsed_text(age);
        if place.is_empty() {
            return time;
        }
        format!("{place}{PART_SEPARATOR}{time}")
    }
}

const fn what_agent_did(kind: NoticeKind) -> &'static str {
    match kind {
        NoticeKind::NeedsYou => "needs an answer",
        NoticeKind::Failed => "has stopped with an error",
        NoticeKind::Done => "has finished",
        NoticeKind::MayBeWaiting => "may be waiting for you",
    }
}
