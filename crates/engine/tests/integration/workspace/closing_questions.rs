use std::sync::Arc;
use std::time::Instant;

use omegaterm_engine::contract::activity::{ExitStatus, PaneActivity, RunningCommand};
use omegaterm_engine::contract::agents::{AgentDescription, AgentId, AgentReport, AgentStatus};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::settings::GeneralSettings;
use omegaterm_engine::workspace::closing::{ClosingQuestion, PaneWork, StoppedWork, WorkKind};

const PANE: PaneId = PaneId::from_number(1);

fn running() -> PaneActivity {
    PaneActivity::Running(RunningCommand {
        text: Some("cargo build".into()),
        started: Instant::now(),
    })
}

fn agent(status: AgentStatus) -> AgentReport {
    AgentReport {
        agent: Arc::new(AgentDescription {
            id: AgentId("claude".into()),
            name: "Claude Code".into(),
            mark: "Cl".into(),
            pastes_images_with_alt_v_on_windows: true,
        }),
        status,
        status_since: Instant::now(),
        current_action: None,
        percentage: None,
    }
}

fn settings(ask_before_stopping: bool) -> GeneralSettings {
    GeneralSettings {
        ask_before_stopping,
        ..GeneralSettings::default()
    }
}

fn command_pane(activity: &PaneActivity) -> PaneWork<'_> {
    PaneWork {
        pane: PANE,
        activity,
        agent: None,
    }
}

#[test]
fn idle_panes_close_without_a_question() {
    let quiet_activities = [
        PaneActivity::Starting,
        PaneActivity::WaitingForCommand,
        PaneActivity::Ended(ExitStatus(1)),
    ];

    let panes = quiet_activities.iter().map(command_pane);

    assert_eq!(
        ClosingQuestion::before_closing(panes, &settings(true)),
        None
    );
}

#[test]
fn a_running_command_asks_unless_the_setting_is_off() {
    let running = running();
    let pane = command_pane(&running);

    let question = ClosingQuestion::before_closing([pane], &settings(true)).unwrap();

    assert_eq!(question.summary(), "1 command");
    assert!(question.can_be_switched_off());
    assert_eq!(
        ClosingQuestion::before_closing([pane], &settings(false)),
        None
    );
}

#[test]
fn an_open_agent_always_asks_whatever_its_status() {
    let activity = running();
    let open_statuses = AgentStatus::ALL
        .iter()
        .filter(|status| **status != AgentStatus::Failed);

    for status in open_statuses {
        let report = agent(*status);
        let pane = PaneWork {
            pane: PANE,
            activity: &activity,
            agent: Some(&report),
        };
        let question = ClosingQuestion::before_closing([pane], &settings(false)).unwrap();
        assert!(!question.can_be_switched_off());
        assert_eq!(
            question.stopped,
            [StoppedWork {
                pane: PANE,
                kind: WorkKind::Agent
            }]
        );
    }
}

#[test]
fn an_agent_whose_program_has_ended_is_not_listed() {
    let ended = agent(AgentStatus::Failed);
    let pane = PaneWork {
        pane: PANE,
        activity: &PaneActivity::WaitingForCommand,
        agent: Some(&ended),
    };

    assert_eq!(
        ClosingQuestion::before_closing([pane], &settings(true)),
        None
    );
}

#[test]
fn quitting_lists_every_agent_and_every_command() {
    let running = running();
    let agents = [AgentStatus::Working, AgentStatus::Idle, AgentStatus::Done].map(agent);
    let agent_panes = agents.iter().map(|report| PaneWork {
        pane: PANE,
        activity: &running,
        agent: Some(report),
    });
    let panes = agent_panes.chain([
        command_pane(&running),
        command_pane(&PaneActivity::WaitingForCommand),
    ]);

    let question = ClosingQuestion::before_closing(panes, &settings(false)).unwrap();

    assert_eq!(question.summary(), "3 agents and 1 command");
    assert_eq!(question.stopped.len(), 4);
}
