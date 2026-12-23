use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{App, AppContext as _, Entity};
use omegaterm_app::alerts::permission::NotificationPermission;
use omegaterm_app::application::engine_link::EngineLink;
use omegaterm_app::application::state::{Application, ApplicationSetup};
use omegaterm_engine::contract::layout::Layout;
use omegaterm_engine::contract::remembered_state::RememberedState;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::{Platform, ShellDescription, ShellId};
use omegaterm_engine::engine::SavedState;
use omegaterm_engine::folders::PersonalFolders;

use super::sample_events::home;
use super::scripted_system::ScriptedSystem;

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
    pub system: ScriptedSystem,
}

pub struct SampleSetup {
    pub platform: Platform,
    pub settings: Settings,
    pub layout: Layout,
    pub is_first_start: bool,
    pub permission: NotificationPermission,
    pub linux_systems: Vec<String>,
}

impl Default for SampleSetup {
    fn default() -> Self {
        Self {
            platform: Platform::Mac,
            settings: Settings::default(),
            layout: Layout::default(),
            is_first_start: false,
            permission: NotificationPermission::Allowed,
            linux_systems: vec!["Ubuntu".into()],
        }
    }
}

impl SampleSetup {
    pub fn open(self, cx: &mut App) -> SampleApplication {
        let requests = SentRequests::default();
        let system = ScriptedSystem::with_permission(self.permission);
        let shells = shells_of(self.platform, self.linux_systems);
        let setup = ApplicationSetup {
            version: env!("CARGO_PKG_VERSION"),
            engine: Rc::new(requests.clone()),
            saved: SavedState {
                settings: Arc::new(self.settings),
                settings_problems: Vec::new(),
                layout: self.layout,
                remembered: RememberedState {
                    history_imported: !self.is_first_start,
                    tips_shown: !self.is_first_start,
                    ..RememberedState::default()
                },
            },
            shells,
            platform: self.platform,
            home: home(),
            folders: PersonalFolders::in_home(&home()),
            system: Rc::new(system.clone()),
        };
        SampleApplication {
            application: cx.new(|cx| Application::new(setup, cx)),
            requests,
            system,
        }
    }
}

fn shells_of(platform: Platform, linux_systems: Vec<String>) -> Vec<ShellDescription> {
    let shells = match platform {
        Platform::Mac => vec![ShellId::Zsh, ShellId::Bash, ShellId::Fish],
        Platform::Windows => [ShellId::PowerShell, ShellId::Cmd, ShellId::GitBash]
            .into_iter()
            .chain(linux_systems.into_iter().map(ShellId::Wsl))
            .collect(),
    };
    shells
        .into_iter()
        .map(|id| ShellDescription {
            program: PathBuf::from(id.to_string()),
            id,
        })
        .collect()
}
