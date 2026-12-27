use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{App, Bounds, Entity, Pixels, point, px, size};
use omegaterm_app::application::open_list::OpenList;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::agents::{AgentDescription, AgentId, AgentReport, AgentStatus};
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::worktrees::RepositoryPlace;

use crate::sample_events::{branch_event, claude, codex, home};
use crate::scene::Scene;

const OVERVIEW: Bounds<Pixels> = Bounds {
    origin: point(px(240.0), px(36.0)),
    size: size(px(620.0), px(396.0)),
};

struct SampleRow {
    tab: &'static str,
    task: Option<&'static str>,
    project: &'static str,
    branch: &'static str,
    agent: AgentDescription,
    status: AgentStatus,
    age: Duration,
}

impl SampleRow {
    fn events(self, pane: PaneId) -> [Event; 3] {
        let folder = home().join(self.project);
        let place = RepositoryPlace {
            project: self.project.into(),
            main_folder: folder.clone(),
            folder,
            worktree: None,
        };
        let now = Instant::now();
        let report = AgentReport {
            agent: Arc::new(self.agent),
            status: self.status,
            status_since: now.checked_sub(self.age).unwrap_or(now),
            current_action: self.task.map(str::to_owned),
            percentage: None,
        };
        [
            Event::Pane {
                pane,
                event: PaneEvent::RepositoryChanged(Some(place)),
            },
            branch_event(pane, self.branch),
            Event::Pane {
                pane,
                event: PaneEvent::AgentChanged(Some(report)),
            },
        ]
    }
}

fn sample_rows() -> [SampleRow; 4] {
    [
        SampleRow {
            tab: "Resize bug",
            task: Some("Fix the resize flicker"),
            project: "omegaTerm",
            branch: "fix/resize",
            agent: claude(),
            status: AgentStatus::NeedsYou,
            age: Duration::from_secs(107),
        },
        SampleRow {
            tab: "Tab bar",
            task: Some("Tab bar: keep the filter while dragging"),
            project: "omegaTerm",
            branch: "ui/tabs",
            agent: codex(),
            status: AgentStatus::Working,
            age: Duration::from_secs(48),
        },
        SampleRow {
            tab: "Checkout tests",
            task: Some("Checkout tests for returning guests"),
            project: "Shop website",
            branch: "test/checkout",
            agent: claude(),
            status: AgentStatus::Done,
            age: Duration::from_secs(200),
        },
        SampleRow {
            tab: "Nightly build",
            task: None,
            project: "Servers",
            branch: "deploy",
            agent: AgentDescription {
                id: AgentId("gemini".into()),
                name: "Gemini CLI".into(),
                mark: "Ge".into(),
                pastes_images_with_alt_v_on_windows: false,
            },
            status: AgentStatus::Failed,
            age: Duration::from_secs(730),
        },
    ]
}

fn show_agents(application: &Entity<Application>, cx: &mut App) {
    application.update(cx, |application, cx| {
        for row in sample_rows() {
            let tabs = &application.workspace().layout().tabs;
            let tab = tabs.iter().find(|tab| tab.name == row.tab).unwrap();
            let pane = tab.splits.pane_ids()[0];
            application.receive_all(row.events(pane).into(), cx);
        }
        application.switch_list(OpenList::Agents, cx);
    });
}

#[test]
fn the_centered_agent_overview_looks_as_accepted() {
    Scene::of("agent_overview", OVERVIEW).assert_matches_in_both_themes(show_agents);
}
