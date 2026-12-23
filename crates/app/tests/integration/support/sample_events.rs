use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use omegaterm_engine::contract::activity::{PaneActivity, RunningCommand};
use omegaterm_engine::contract::agents::{AgentDescription, AgentId, AgentReport, AgentStatus};
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;

pub fn home() -> PathBuf {
    std::env::temp_dir()
}

pub fn agent_event(pane: PaneId, status: AgentStatus) -> Event {
    let agent = AgentDescription {
        id: AgentId("claude".into()),
        name: "Claude Code".into(),
        mark: "Cl".into(),
    };
    Event::Pane {
        pane,
        event: PaneEvent::AgentChanged(Some(AgentReport {
            agent: Arc::new(agent),
            status,
            status_since: moments_ago(),
            current_action: Some("Editing the tab bar".into()),
            percentage: None,
        })),
    }
}

pub fn running_event(pane: PaneId, command: &str) -> Event {
    Event::Pane {
        pane,
        event: PaneEvent::ActivityChanged(PaneActivity::Running(RunningCommand {
            text: Some(command.into()),
            started: moments_ago(),
        })),
    }
}

fn moments_ago() -> Instant {
    const TIME_SINCE_START: Duration = Duration::from_millis(107_500);
    let now = Instant::now();
    now.checked_sub(TIME_SINCE_START).unwrap_or(now)
}
