use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{App, AppContext as _, Entity};
use omegaterm_app::application::engine_link::EngineLink;
use omegaterm_app::application::state::{Application, ApplicationSetup};
use omegaterm_engine::contract::activity::{PaneActivity, RunningCommand};
use omegaterm_engine::contract::agents::{AgentDescription, AgentId, AgentReport, AgentStatus};
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::Layout;
use omegaterm_engine::contract::remembered_state::RememberedState;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::{Platform, ShellDescription, ShellId};
use omegaterm_engine::engine::SavedState;

#[derive(Clone, Default)]
pub struct SentRequests(Rc<RefCell<Vec<Request>>>);

impl EngineLink for SentRequests {
    fn request(&self, request: Request) {
        self.0.borrow_mut().push(request);
    }
}

impl SentRequests {
    pub fn all(&self) -> Vec<Request> {
        self.0.borrow().clone()
    }
}

pub struct SampleApplication {
    pub application: Entity<Application>,
    pub requests: SentRequests,
}

pub struct SampleSetup {
    pub platform: Platform,
    pub settings: Settings,
    pub layout: Layout,
    pub is_first_start: bool,
}

impl Default for SampleSetup {
    fn default() -> Self {
        Self {
            platform: Platform::Mac,
            settings: Settings::default(),
            layout: Layout::default(),
            is_first_start: false,
        }
    }
}

impl SampleSetup {
    pub fn open(self, cx: &mut App) -> SampleApplication {
        let requests = SentRequests::default();
        let setup = ApplicationSetup {
            engine: Rc::new(requests.clone()),
            saved: SavedState {
                settings: Arc::new(self.settings),
                settings_problems: Vec::new(),
                layout: self.layout,
                remembered: RememberedState {
                    history_imported: !self.is_first_start,
                    ..RememberedState::default()
                },
            },
            shells: shells_of(self.platform),
            platform: self.platform,
            home: home(),
            settings_file: home().join(".omegaterm/settings.toml"),
        };
        SampleApplication {
            application: cx.new(|cx| Application::new(setup, cx)),
            requests,
        }
    }
}

pub fn home() -> PathBuf {
    std::env::temp_dir()
}

fn shells_of(platform: Platform) -> Vec<ShellDescription> {
    let shells = match platform {
        Platform::Mac => vec![ShellId::Zsh, ShellId::Bash, ShellId::Fish],
        Platform::Windows => vec![
            ShellId::PowerShell,
            ShellId::Cmd,
            ShellId::GitBash,
            ShellId::Wsl("Ubuntu".into()),
        ],
    };
    shells
        .into_iter()
        .map(|id| ShellDescription {
            program: PathBuf::from(id.to_string()),
            id,
        })
        .collect()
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
