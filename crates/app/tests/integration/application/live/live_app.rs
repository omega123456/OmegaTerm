use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{Context, Entity, TestAppContext};
use omegaterm_app::alerts::permission::NotificationPermission;
use omegaterm_app::application;
use omegaterm_app::application::starting::open_application;
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::activity::PaneActivity;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::input::{Key, KeyAction, KeyPress, Modifiers, NamedKey};
use omegaterm_engine::contract::requests::PaneRequest;
use omegaterm_engine::engine::EnginePlaces;
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};
use omegaterm_engine::workspace::state::Workspace;
use omegaterm_engine::workspace::tab_room::{CellSpan, TabRoom};

use crate::support::scripted_system::ScriptedSystem;

const LONGEST_WAIT: Duration = Duration::from_secs(8);
const TIME_BETWEEN_LOOKS: Duration = Duration::from_millis(5);
const LARGE_ROOM: TabRoom = TabRoom {
    whole_tab: CellSpan {
        columns: 200.0,
        rows: 60.0,
    },
    lost_in_each_pane: CellSpan {
        columns: 0.0,
        rows: 0.0,
    },
};

pub struct LiveApp<'test> {
    pub application: Entity<Application>,
    cx: &'test mut TestAppContext,
}

pub fn full_path(folder: &Path) -> PathBuf {
    let whole = folder.canonicalize().unwrap();
    let text = whole.to_str().unwrap();
    text.strip_prefix(r"\\?\").unwrap_or(text).into()
}

fn quiet_system() -> ScriptedSystem {
    ScriptedSystem::with_permission(NotificationPermission::Allowed)
}

impl<'test> LiveApp<'test> {
    pub fn start_in(home: &Path, cx: &'test mut TestAppContext) -> Self {
        cx.executor().allow_parking();
        cx.update(application::prepare);
        let places = EnginePlaces {
            folders: PersonalFolders::in_home(home),
            bundled: BundledFolders::of_current_program().unwrap(),
            rule_publisher: None,
        };
        let application = cx
            .update(|cx| open_application(places, Rc::new(quiet_system()), cx))
            .unwrap();
        application.update(cx, |application, _| application.note_room(LARGE_ROOM));
        Self { application, cx }
    }

    pub fn change<Answer>(
        &mut self,
        change: impl FnOnce(&mut Application, &mut Context<Application>) -> Answer,
    ) -> Answer {
        let answer = self.application.update(self.cx, change);
        self.cx.run_until_parked();
        answer
    }

    pub fn workspace(&self) -> Workspace {
        self.application
            .read_with(self.cx, |application, _| application.workspace().clone())
    }

    pub fn focused_pane(&self) -> PaneId {
        self.workspace().focused_pane().unwrap().id
    }

    pub fn wait_until(&mut self, what: &str, is_true: impl Fn(&Application) -> bool) {
        let give_up = Instant::now() + LONGEST_WAIT;
        while !self.looks(&is_true) {
            assert!(Instant::now() < give_up, "waited in vain until {what}");
            std::thread::sleep(TIME_BETWEEN_LOOKS);
        }
    }

    fn looks(&mut self, is_true: &impl Fn(&Application) -> bool) -> bool {
        self.cx.run_until_parked();
        self.application
            .read_with(self.cx, |application, _| is_true(application))
    }

    pub fn wait_for_every_shell(&mut self) {
        self.wait_until("every shell waits for a command", |application| {
            application
                .workspace()
                .all_panes()
                .into_iter()
                .all(|pane| is_ready(application, pane))
        });
    }

    pub fn enter(&mut self, command: &str) {
        let pane = self.focused_pane();
        let text = command.to_owned();
        self.change(|application, _| {
            application.request_from_pane(pane, PaneRequest::TypeText(text));
            application.request_from_pane(pane, PaneRequest::PressKey(enter_key()));
        });
    }

    pub fn end(mut self) {
        self.change(|application, _| application.release_engine());
    }
}

fn is_ready(application: &Application, pane: PaneId) -> bool {
    application
        .pane(pane)
        .is_some_and(|state| state.activity == PaneActivity::WaitingForCommand)
}

fn enter_key() -> KeyPress {
    KeyPress {
        key: Key::Named(NamedKey::Enter),
        modifiers: Modifiers::default(),
        produced_text: None,
        action: KeyAction::Press,
    }
}
