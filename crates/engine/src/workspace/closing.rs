use crate::contract::activity::PaneActivity;
use crate::contract::agents::{AgentReport, AgentStatus};
use crate::contract::identifiers::PaneId;
use crate::contract::settings::GeneralSettings;

#[derive(Clone, Copy, Debug)]
pub struct PaneWork<'pane> {
    pub pane: PaneId,
    pub activity: &'pane PaneActivity,
    pub agent: Option<&'pane AgentReport>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorkKind {
    Agent,
    Command,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StoppedWork {
    pub pane: PaneId,
    pub kind: WorkKind,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ClosingQuestion {
    pub stopped: Vec<StoppedWork>,
}

impl PaneWork<'_> {
    fn kind(&self) -> Option<WorkKind> {
        if self.has_open_agent() {
            return Some(WorkKind::Agent);
        }
        self.activity.is_running().then_some(WorkKind::Command)
    }

    fn has_open_agent(&self) -> bool {
        self.agent
            .is_some_and(|agent| agent.status != AgentStatus::Failed)
    }
}

impl WorkKind {
    const fn word(self) -> &'static str {
        match self {
            Self::Agent => "agent",
            Self::Command => "command",
        }
    }
}

impl ClosingQuestion {
    pub fn before_closing<'pane>(
        panes: impl IntoIterator<Item = PaneWork<'pane>>,
        settings: &GeneralSettings,
    ) -> Option<Self> {
        let stopped: Vec<StoppedWork> = panes
            .into_iter()
            .filter_map(|work| {
                work.kind().map(|kind| StoppedWork {
                    pane: work.pane,
                    kind,
                })
            })
            .collect();
        let question = Self { stopped };
        let is_needed =
            question.has_agent() || (settings.ask_before_stopping && !question.stopped.is_empty());
        is_needed.then_some(question)
    }

    pub fn can_be_switched_off(&self) -> bool {
        !self.has_agent()
    }

    pub fn summary(&self) -> String {
        [WorkKind::Agent, WorkKind::Command]
            .into_iter()
            .filter_map(|kind| self.count_text(kind))
            .collect::<Vec<_>>()
            .join(" and ")
    }

    fn has_agent(&self) -> bool {
        self.count_of(WorkKind::Agent) > 0
    }

    fn count_of(&self, kind: WorkKind) -> usize {
        self.stopped.iter().filter(|work| work.kind == kind).count()
    }

    fn count_text(&self, kind: WorkKind) -> Option<String> {
        let word = kind.word();
        match self.count_of(kind) {
            0 => None,
            1 => Some(format!("1 {word}")),
            count => Some(format!("{count} {word}s")),
        }
    }
}
