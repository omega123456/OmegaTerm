use std::sync::Arc;
use std::time::{Duration, Instant};

use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::agents::{AgentDescription, AgentReport, AgentStatus};
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::contract::worktrees::RepositoryPlace;

use crate::support::sample_events::{branch_event, claude, codex, home};
use crate::support::window_tester::WindowTester;
use crate::support::worktrees::{main_checkout, repository_event, worktree_event};

use super::support::{open_named_tab, rename_shown_tab};

pub struct HiddenAgents {
    pub waiting: PaneId,
    pub working: PaneId,
    pub failed: PaneId,
}

pub struct AgentSample<'text> {
    pub agent: AgentDescription,
    pub status: AgentStatus,
    pub task: Option<&'text str>,
    pub age: Duration,
}

pub fn agent_with(pane: PaneId, sample: AgentSample<'_>) -> Event {
    Event::Pane {
        pane,
        event: PaneEvent::AgentChanged(Some(AgentReport {
            agent: Arc::new(sample.agent),
            status: sample.status,
            status_since: Instant::now() - sample.age,
            current_action: sample.task.map(str::to_owned),
            percentage: None,
        })),
    }
}

pub fn agents_in_three_places(window: &mut WindowTester<'_>) -> HiddenAgents {
    rename_shown_tab("Window bugs", window);
    let waiting = window.focused_pane();
    window.receive(repository_event(waiting, main_checkout()));
    window.split_to_the_right();
    let working = window.focused_pane();
    window.receive(worktree_event(working, "ui/tabs"));
    window.receive(branch_event(working, "ui/tabs"));
    window.press_shortcut(ShortcutAction::Zoom);
    let failed = open_named_tab("Nightly build", window);
    let other_folder = home().join("another").join("omegaTerm");
    let unrelated = RepositoryPlace {
        main_folder: other_folder.clone(),
        folder: other_folder,
        ..main_checkout()
    };
    window.receive(repository_event(failed, unrelated));
    window.receive(branch_event(failed, "deploy"));
    HiddenAgents {
        waiting,
        working,
        failed,
    }
}

pub fn hidden_agents(window: &mut WindowTester<'_>) -> HiddenAgents {
    let agents = agents_in_three_places(window);
    window.receive(agent_with(
        agents.waiting,
        AgentSample {
            agent: claude(),
            status: AgentStatus::NeedsYou,
            task: Some("Fix resize flicker"),
            age: Duration::from_secs(107),
        },
    ));
    window.receive(agent_with(
        agents.working,
        AgentSample {
            agent: codex(),
            status: AgentStatus::Working,
            task: Some("Keep filter while dragging"),
            age: Duration::from_secs(4_200),
        },
    ));
    window.receive(agent_with(
        agents.failed,
        AgentSample {
            agent: claude(),
            status: AgentStatus::Failed,
            task: None,
            age: Duration::from_secs(120),
        },
    ));
    window.change(Application::open_default_tab);
    agents
}
