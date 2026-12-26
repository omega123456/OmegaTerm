use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use omegaterm_engine::contract::activity::{ExitStatus, PaneActivity, RunningCommand};
use omegaterm_engine::contract::agents::{
    AgentDescription, AgentId, AgentReport, AgentStatus, PanePlace,
};
use omegaterm_engine::contract::background_agents::{
    BackgroundAgent, BackgroundAgentId, BackgroundStarter,
};
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::PaneAgent;
use omegaterm_engine::contract::notices::{CommandNotice, Notice, NoticeEvent, NoticeKind};
use omegaterm_engine::contract::remote::{ServerName, ShownFolder};

const TIME_BUILDING: Duration = Duration::from_secs(128);
const TIME_SINCE_START: Duration = Duration::from_millis(107_500);

pub fn home() -> PathBuf {
    std::env::temp_dir()
}

pub fn agent_event(pane: PaneId, status: AgentStatus) -> Event {
    event_of_agent(claude(), pane, status)
}

pub fn event_of_agent(agent: AgentDescription, pane: PaneId, status: AgentStatus) -> Event {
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

pub fn claude() -> AgentDescription {
    AgentDescription {
        id: AgentId("claude".into()),
        name: "Claude Code".into(),
        mark: "Cl".into(),
        pastes_images_with_alt_v_on_windows: true,
    }
}

pub fn codex() -> AgentDescription {
    AgentDescription {
        id: AgentId("codex".into()),
        name: "Codex".into(),
        mark: "Cx".into(),
        pastes_images_with_alt_v_on_windows: false,
    }
}

pub fn notice_event(pane: PaneId, kind: NoticeKind) -> Event {
    Event::Notice(NoticeEvent::Created(Notice {
        pane,
        kind,
        agent: Arc::new(claude()),
        place: sample_place(),
        created: SystemTime::now() - TIME_SINCE_START,
        is_read: !kind.asks_for_attention(),
    }))
}

pub fn command_notice_event(pane: PaneId, exit_status: Option<ExitStatus>) -> Event {
    Event::Notice(NoticeEvent::CommandEnded(CommandNotice {
        pane,
        program: exit_status.map(|_| "cargo".into()),
        exit_status,
        duration: TIME_BUILDING,
        place: sample_place(),
        created: SystemTime::now() - TIME_SINCE_START,
    }))
}

pub fn background_agent(name: &str, starter: BackgroundStarter) -> BackgroundAgent {
    let id = BackgroundAgentId {
        agent: AgentId("claude".into()),
        login_folder: Some(home().join("a-private-login")),
        session: format!("job-{name}"),
    };
    BackgroundAgent {
        description: Arc::new(claude()),
        attached: PaneAgent {
            agent: id.agent.clone(),
            launcher: "claude".into(),
            conversation: Some(format!("conversation-{name}")),
            login_folder: id.login_folder.clone(),
            background_session: Some(id.session.clone()),
        },
        id,
        name: name.into(),
        folder: home(),
        starter,
        status: AgentStatus::Working,
        started: SystemTime::UNIX_EPOCH,
        is_new: true,
    }
}

fn sample_place() -> PanePlace {
    PanePlace {
        tab_name: "Resize bug".into(),
        project: None,
        branch: Some("main".into()),
    }
}

pub fn project_event(pane: PaneId, project: &str) -> Event {
    Event::Pane {
        pane,
        event: PaneEvent::ProjectChanged(Some(project.into())),
    }
}

pub fn branch_event(pane: PaneId, branch: &str) -> Event {
    Event::Pane {
        pane,
        event: PaneEvent::BranchChanged(Some(branch.into())),
    }
}

pub fn server_event(pane: PaneId, server: Option<&str>) -> Event {
    Event::Pane {
        pane,
        event: PaneEvent::ServerChanged(server.map(ServerName::new)),
    }
}

pub fn shown_folder_event(pane: PaneId, folder: Option<&str>) -> Event {
    Event::Pane {
        pane,
        event: PaneEvent::ShownFolderChanged(folder.map(ShownFolder::new)),
    }
}

pub const fn waiting_event(pane: PaneId) -> Event {
    Event::Pane {
        pane,
        event: PaneEvent::ActivityChanged(PaneActivity::WaitingForCommand),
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
    let now = Instant::now();
    now.checked_sub(TIME_SINCE_START).unwrap_or(now)
}
