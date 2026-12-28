use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use futures::channel::oneshot::channel;
use gpui::{App, AppContext as _, Entity, SystemNotification, Window};
use jiff::civil::{DateTime, datetime};
use omegaterm_app::alerts::permission::NotificationPermission;
use omegaterm_app::alerts::sound::Tune;
use omegaterm_app::application::engine_link::EngineLink;
use omegaterm_app::application::link_opening::LinkOpening;
use omegaterm_app::application::state::{Application, ApplicationSetup};
use omegaterm_app::application::system_link::{PermissionAnswer, SystemLink};
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::colours::ColourChanges;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::{GroupId, PaneId, TabId};
use omegaterm_engine::contract::layout::{
    GROUP_COLOURS, Group, Layout, LayoutPane, NameOrigin, Split, SplitDirection, SplitTree, Tab,
    TabIcon,
};
use omegaterm_engine::contract::remembered_state::RememberedState;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::{Platform, ShellDescription, ShellId};
use omegaterm_engine::contract::snapshot::{Cell, PaneSnapshot, SnapshotRow};
use omegaterm_engine::engine::SavedState;
use omegaterm_engine::folders::PersonalFolders;

use crate::sample_events::{agent_event, branch_event, home, project_event, running_event};

const HALF: f64 = 0.5;
const ONE_THIRD: f64 = 1.0 / 3.0;

pub const NOW: DateTime = datetime(2026, 12, 25, 14, 20, 0, 0);

struct NoEngine;

impl EngineLink for NoEngine {
    fn request(&self, _request: Request) {}
}

struct QuietSystem;

impl QuietSystem {
    fn permission() -> PermissionAnswer {
        let (send_answer, answer) = channel();
        send_answer.send(NotificationPermission::Denied).unwrap();
        answer
    }
}

impl SystemLink for QuietSystem {
    fn look_up_permission(&self) -> PermissionAnswer {
        Self::permission()
    }

    fn ask_for_permission(&self) -> PermissionAnswer {
        Self::permission()
    }

    fn open_notification_settings(&self, _cx: &App) {}
    fn show_notification(&self, _notification: SystemNotification, _cx: &App) {}
    fn dismiss_notification(&self, _tag: &str, _cx: &App) {}
    fn show_unread_count(&self, _count: usize, _window: &Window) {}
    fn play(&self, _tune: Tune) {}
    fn open_link(&self, _opening: LinkOpening, _cx: &App) {}
    fn open_in_editor(&self, _file: &Path) {}

    fn local_time(&self) -> DateTime {
        NOW
    }
}

fn described(id: ShellId) -> ShellDescription {
    ShellDescription {
        program: PathBuf::from(id.to_string()),
        id,
    }
}

pub fn sample_window(settings: Settings, cx: &mut App) -> Entity<Application> {
    SampleWindow {
        settings,
        shown_panes: three_panes(),
    }
    .open(cx)
}

pub struct SampleWindow {
    pub settings: Settings,
    pub shown_panes: SplitTree,
}

pub struct SampleApplication {
    pub platform: Platform,
    pub shells: Vec<ShellId>,
    pub settings: Settings,
    pub layout: Layout,
}

impl SampleApplication {
    pub fn open(self, cx: &mut App) -> Entity<Application> {
        let setup = ApplicationSetup {
            version: "0.0.1",
            engine: Rc::new(NoEngine),
            saved: SavedState {
                settings: Arc::new(self.settings),
                settings_problems: Vec::new(),
                layout: self.layout,
                remembered: RememberedState {
                    tips_shown: true,
                    ..RememberedState::default()
                },
            },
            shells: self.shells.into_iter().map(described).collect(),
            platform: self.platform,
            home: home(),
            folders: PersonalFolders::in_home(&home()),
            system: Rc::new(QuietSystem),
        };
        cx.new(|cx| Application::new(setup, cx))
    }
}

impl SampleWindow {
    pub fn open(self, cx: &mut App) -> Entity<Application> {
        let application = SampleApplication {
            platform: Platform::Mac,
            shells: vec![ShellId::Zsh, ShellId::Bash, ShellId::Fish],
            settings: self.settings,
            layout: sample_layout(self.shown_panes),
        }
        .open(cx);
        application.update(cx, |application, cx| {
            application.receive_all(sample_events(application), cx);
        });
        application
    }
}

fn sample_layout(shown_panes: SplitTree) -> Layout {
    let project = group("omegaTerm", 0);
    let shop = group("Shop website", 1);
    let servers = Group {
        is_folded: true,
        ..group("Servers", 2)
    };
    let tabs = vec![
        Tab {
            lists_panes: true,
            ..tab_in(&project, tab("Tab bar", Some(TabIcon::Wrench), shown_panes))
        },
        tab_in(&project, tab("Resize bug", None, pane())),
        tab_in(&shop, tab("Checkout tests", None, pane())),
        tab_in(&shop, tab("Dev server", Some(TabIcon::Globe), pane())),
        tab_in(&servers, tab("staging-web", Some(TabIcon::Server), pane())),
        tab_in(&servers, tab("Nightly build", None, pane())),
        tab("Notes", Some(TabIcon::Book), pane()),
    ];
    Layout {
        active_tab: tabs.first().map(|tab| tab.id),
        groups: vec![project, shop, servers],
        tabs,
        ..Layout::default()
    }
}

pub fn group(name: &str, colour: usize) -> Group {
    Group {
        id: GroupId::unique(),
        name: name.into(),
        colour: GROUP_COLOURS[colour],
        is_folded: false,
        colors: ColourChanges::new(),
    }
}

pub fn tab(name: &str, icon: Option<TabIcon>, splits: SplitTree) -> Tab {
    Tab {
        id: TabId::unique(),
        name: name.into(),
        name_origin: Some(NameOrigin::Person),
        icon,
        group: None,
        lists_panes: false,
        focused_pane: *splits.pane_ids().last().unwrap(),
        zoomed_pane: None,
        colors: ColourChanges::new(),
        splits,
    }
}

pub fn tab_in(group: &Group, tab: Tab) -> Tab {
    Tab {
        group: Some(group.id),
        ..tab
    }
}

fn pane() -> SplitTree {
    pane_with(ShellId::Zsh)
}

pub fn pane_with(shell: ShellId) -> SplitTree {
    SplitTree::Pane(LayoutPane {
        id: PaneId::unique(),
        shell,
        folder: home(),
        agent: None,
    })
}

pub fn two_panes(first_share: f64) -> SplitTree {
    SplitTree::Split(Box::new(Split {
        first_share,
        ..Split::in_half(SplitDirection::SideBySide, pane(), pane())
    }))
}

pub fn six_panes() -> SplitTree {
    let rows = Split::in_half(SplitDirection::Stacked, three_columns(), three_columns());
    SplitTree::Split(Box::new(rows))
}

fn three_columns() -> SplitTree {
    let columns = Split {
        first_share: ONE_THIRD,
        ..Split::in_half(SplitDirection::SideBySide, pane(), two_panes(HALF))
    };
    SplitTree::Split(Box::new(columns))
}

fn three_panes() -> SplitTree {
    let right = Split {
        first_share: 0.36,
        ..Split::in_half(SplitDirection::Stacked, pane(), pane())
    };
    let whole = Split {
        first_share: 0.54,
        ..Split::in_half(
            SplitDirection::SideBySide,
            pane(),
            SplitTree::Split(Box::new(right)),
        )
    };
    SplitTree::Split(Box::new(whole))
}

pub fn sample_events(application: &Application) -> Vec<Event> {
    let pane_of = |name: &str, position: usize| {
        let tabs = &application.workspace().layout().tabs;
        let tab = tabs.iter().find(|tab| tab.name == name).unwrap();
        tab.splits.pane_ids()[position]
    };
    let folders = application
        .workspace()
        .all_panes()
        .into_iter()
        .flat_map(|pane| {
            [
                from_pane(pane, PaneEvent::FolderChanged(project_folder())),
                project_event(pane, "omegaTerm"),
                branch_event(pane, "main"),
                screen_event(pane),
            ]
        });
    folders
        .chain([
            agent_event(pane_of("Tab bar", 0), AgentStatus::Working),
            running_event(pane_of("Tab bar", 1), "cargo build --release"),
            agent_event(pane_of("Resize bug", 0), AgentStatus::NeedsYou),
            agent_event(pane_of("Checkout tests", 0), AgentStatus::Done),
            running_event(pane_of("Dev server", 0), "pnpm dev"),
            agent_event(pane_of("Nightly build", 0), AgentStatus::Failed),
        ])
        .collect()
}

fn project_folder() -> PathBuf {
    home().join("code/omegaTerm")
}

pub const fn from_pane(pane: PaneId, event: PaneEvent) -> Event {
    Event::Pane { pane, event }
}

pub fn screen_event(pane: PaneId) -> Event {
    let lines = [
        "~/code/omegaTerm main",
        "git status --short",
        "M src/tab_bar.rs",
    ];
    let output_rows = lines.into_iter().map(row).map(Arc::new).collect();
    let snapshot = PaneSnapshot {
        output_rows,
        ..PaneSnapshot::default()
    };
    from_pane(pane, PaneEvent::ScreenChanged(Arc::new(snapshot)))
}

fn row(text: &str) -> SnapshotRow {
    SnapshotRow {
        cells: text
            .chars()
            .map(|character| Cell {
                character,
                ..Cell::default()
            })
            .collect(),
        continues_on_next_row: false,
    }
}
