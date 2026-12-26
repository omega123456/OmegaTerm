use gpui::{App, Bounds, Entity, Pixels, point, px, size};
use omegaterm_app::application::open_list::OpenList;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::agents::{AgentDescription, AgentId, AgentStatus};
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::worktrees::RepositoryPlace;

use crate::sample_events::{branch_event, claude, codex, event_of_agent, home};
use crate::scene::Scene;

const OVERVIEW: Bounds<Pixels> = Bounds {
    origin: point(px(366.0), px(123.0)),
    size: size(px(368.0), px(414.0)),
};

struct SampleRow {
    tab: &'static str,
    project: &'static str,
    branch: &'static str,
    agent: AgentDescription,
    status: AgentStatus,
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
        [
            Event::Pane {
                pane,
                event: PaneEvent::RepositoryChanged(Some(place)),
            },
            branch_event(pane, self.branch),
            event_of_agent(self.agent, pane, self.status),
        ]
    }
}

fn sample_rows() -> [SampleRow; 4] {
    [
        SampleRow {
            tab: "Resize bug",
            project: "omegaTerm",
            branch: "fix/resize",
            agent: claude(),
            status: AgentStatus::NeedsYou,
        },
        SampleRow {
            tab: "Tab bar",
            project: "omegaTerm",
            branch: "ui/tabs",
            agent: codex(),
            status: AgentStatus::Working,
        },
        SampleRow {
            tab: "Checkout tests",
            project: "Shop website",
            branch: "test/checkout",
            agent: claude(),
            status: AgentStatus::Done,
        },
        SampleRow {
            tab: "Nightly build",
            project: "Servers",
            branch: "deploy",
            agent: AgentDescription {
                id: AgentId("gemini".into()),
                name: "Gemini CLI".into(),
                mark: "Ge".into(),
                pastes_images_with_alt_v_on_windows: false,
            },
            status: AgentStatus::Failed,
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
