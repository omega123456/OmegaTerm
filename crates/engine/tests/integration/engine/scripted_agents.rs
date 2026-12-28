use std::fs;
use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel::{Receiver, unbounded};
use omegaterm_engine::agents::rule_updates::Publisher;
use omegaterm_engine::contract::activity::ExitStatus;
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::{PaneId, TabId};
use omegaterm_engine::contract::input::Modifiers;
use omegaterm_engine::contract::layout::{Layout, LayoutPane, NameOrigin, SplitTree, Tab};
use omegaterm_engine::contract::notices::{NoticeEvent, NoticeKind, NoticeRequest};
use omegaterm_engine::contract::requests::{PaneRequest, Request, VisiblePanes};
use omegaterm_engine::contract::settings::{SettingChange, Settings};
use omegaterm_engine::contract::shells::{PaneLaunch, ShellId};
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::engine::{Engine, EnginePlaces};
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};
use tempfile::TempDir;

use super::pane_tester::character_with;
use super::project_names::write_repository;
use crate::agents::rule_updates::publisher_of;

const LONGEST_WAIT: Duration = Duration::from_secs(8);
const TAB_NAME: &str = "Resize bug";
const ASKING_SCREEN: &str = include_str!("../agents/screens/claude-asking.txt");
const PRETEND_CLAUDE: &str = "cat screen.txt\nread answer\nexit 3\n";
const START_AS_CLAUDE: &str = "(exec -a claude /bin/sh pretend-claude)";
const LONG_COMMAND: &str = "TOKEN=hunter2 sh -c 'sleep 1; exit 3'";
const ROOM_FOR_THE_SCREEN: PaneSize = PaneSize {
    columns: 120,
    rows: 40,
};

const PROJECT: &str = "shop";

struct AgentPlan {
    rule_publisher: Option<Publisher>,
    tab_name: &'static str,
    name_origin: NameOrigin,
    branch: Option<&'static str>,
    first_command: &'static str,
}

impl Default for AgentPlan {
    fn default() -> Self {
        Self {
            rule_publisher: None,
            tab_name: TAB_NAME,
            name_origin: NameOrigin::Person,
            branch: None,
            first_command: START_AS_CLAUDE,
        }
    }
}

struct AgentTester {
    engine: Engine,
    events: Receiver<Event>,
    pane: PaneId,
    _home: TempDir,
}

impl AgentTester {
    fn start_pretend_claude() -> Self {
        Self::start(AgentPlan::default())
    }

    fn start(plan: AgentPlan) -> Self {
        let home = TempDir::new().unwrap();
        let folder = home.path().join(PROJECT);
        fs::create_dir(&folder).unwrap();
        if let Some(branch) = plan.branch {
            write_repository(&folder, branch);
        }
        fs::write(folder.join("screen.txt"), ASKING_SCREEN).unwrap();
        fs::write(folder.join("pretend-claude"), PRETEND_CLAUDE).unwrap();
        let (sender, events) = unbounded();
        let places = EnginePlaces {
            folders: PersonalFolders::in_home(home.path()),
            bundled: BundledFolders::of_current_program().unwrap(),
            rule_publisher: plan.rule_publisher,
        };
        let receiver = Arc::new(move |event| {
            let _ = sender.send(event);
        });
        let engine = Engine::open(places, receiver).unwrap().engine;
        let pane = PaneId::unique();
        let launch = PaneLaunch {
            pane,
            shell: ShellId::Zsh,
            folder,
            first_command: Some(plan.first_command.into()),
            resumed_agent: None,
            is_agent_wanted_now: false,
        };
        let tab = Tab {
            name: plan.tab_name.into(),
            name_origin: Some(plan.name_origin),
            ..tab_with(&launch)
        };
        engine.request(Request::SaveLayout(Layout {
            tabs: vec![tab],
            ..Layout::default()
        }));
        engine.request(Request::OpenPane {
            launch,
            size: ROOM_FOR_THE_SCREEN,
        });
        Self {
            engine,
            events,
            pane,
            _home: home,
        }
    }

    fn wait_for<Found>(&self, what: &str, find: impl Fn(Event) -> Option<Found>) -> Found {
        std::iter::from_fn(|| self.events.recv_timeout(LONGEST_WAIT).ok())
            .find_map(find)
            .unwrap_or_else(|| panic!("waited in vain for {what}"))
    }

    fn wait_for_status(&self, wanted: AgentStatus) {
        self.wait_for(wanted.label(), |event| {
            status_in(&event).filter(|status| *status == wanted)
        });
    }

    fn wait_for_notice(&self, what: &str) -> NoticeEvent {
        self.wait_for(what, notice_in)
    }

    fn show_pane(&self) {
        self.engine
            .request(Request::ReportVisiblePanes(VisiblePanes {
                panes: vec![self.pane],
                is_app_in_front: true,
            }));
    }

    fn answer_the_question(&self) {
        self.engine.request(Request::Pane {
            pane: self.pane,
            request: PaneRequest::TypeText("yes\r".into()),
        });
    }

    fn press_control_c(&self) {
        let modifiers = Modifiers {
            control: true,
            ..Modifiers::default()
        };
        self.engine.request(Request::Pane {
            pane: self.pane,
            request: PaneRequest::PressKey(character_with('c', modifiers, None)),
        });
    }
}

const fn status_in(event: &Event) -> Option<AgentStatus> {
    let Event::Pane {
        event: PaneEvent::AgentChanged(Some(report)),
        ..
    } = event
    else {
        return None;
    };
    Some(report.status)
}

fn notice_in(event: Event) -> Option<NoticeEvent> {
    let Event::Notice(notice) = event else {
        return None;
    };
    Some(notice)
}

pub fn tab_with(launch: &PaneLaunch) -> Tab {
    let pane = LayoutPane {
        id: launch.pane,
        shell: launch.shell.clone(),
        folder: launch.folder.clone(),
        agent: launch.resumed_agent.clone(),
    };
    Tab {
        id: TabId::unique(),
        name: TAB_NAME.into(),
        name_origin: None,
        icon: None,
        group: None,
        lists_panes: false,
        focused_pane: launch.pane,
        zoomed_pane: None,
        colors: Default::default(),
        splits: SplitTree::Pane(pane),
    }
}

#[test]
fn a_question_in_a_hidden_pane_becomes_a_notice_until_the_pane_is_seen() {
    let agent = AgentTester::start_pretend_claude();

    let NoticeEvent::Created(notice) = agent.wait_for_notice("the question") else {
        panic!("the first notice event must create a notice");
    };
    assert_eq!(notice.kind, NoticeKind::NeedsYou);
    assert_eq!(notice.agent.name, "Claude Code");
    assert_eq!(notice.place.tab_name, TAB_NAME);
    assert_eq!(notice.place.project, None);

    agent.show_pane();
    let seen = agent.wait_for_notice("the read notice");
    assert_eq!(seen, NoticeEvent::Read(agent.pane));
}

#[test]
fn a_long_command_in_a_hidden_pane_becomes_a_notice_without_its_arguments() {
    let tester = AgentTester::start(AgentPlan {
        first_command: LONG_COMMAND,
        ..AgentPlan::default()
    });
    tester
        .engine
        .use_settings(Settings::default().with_change(SettingChange::CommandAlertsFrom(1)));

    let NoticeEvent::CommandEnded(notice) = tester.wait_for_notice("the end") else {
        panic!("the first notice event must tell about the command");
    };

    assert_eq!(notice.program.as_deref(), Some("sh"));
    assert_eq!(notice.exit_status, Some(ExitStatus(3)));
    assert_eq!(notice.place.tab_name, TAB_NAME);
    assert!(!format!("{notice:?}").contains("hunter2"));
}

#[test]
fn a_notice_names_the_project_when_the_tab_is_named_after_another_one() {
    let project_beside = |tab_name: &'static str| {
        let agent = AgentTester::start(AgentPlan {
            tab_name,
            name_origin: NameOrigin::Automatic,
            ..AgentPlan::default()
        });
        let NoticeEvent::Created(notice) = agent.wait_for_notice("the question") else {
            panic!("the first notice event must create a notice");
        };
        assert_eq!(notice.place.tab_name, tab_name);
        notice.place.project
    };

    assert_eq!(project_beside("omegaTerm").as_deref(), Some(PROJECT));
    assert_eq!(project_beside(PROJECT), None);
}

#[test]
fn a_notice_does_not_repeat_the_branch_that_an_automatic_name_tells() {
    let branch_beside = |name_origin: NameOrigin| {
        let agent = AgentTester::start(AgentPlan {
            tab_name: "quiet-otter",
            name_origin,
            branch: Some("worktree-quiet-otter"),
            ..AgentPlan::default()
        });
        let NoticeEvent::Created(notice) = agent.wait_for_notice("the question") else {
            panic!("the first notice event must create a notice");
        };
        notice.place.branch
    };

    assert_eq!(branch_beside(NameOrigin::Automatic), None);
    let branch = branch_beside(NameOrigin::Person);
    assert_eq!(branch.as_deref(), Some("worktree-quiet-otter"));
}

#[test]
fn an_agent_that_ends_with_an_error_has_failed() {
    let agent = AgentTester::start_pretend_claude();
    agent.show_pane();
    agent.wait_for_status(AgentStatus::NeedsYou);

    agent.answer_the_question();

    agent.wait_for_status(AgentStatus::Failed);
}

#[test]
fn an_agent_that_ends_after_control_c_has_stopped() {
    let agent = AgentTester::start_pretend_claude();
    agent.show_pane();
    agent.wait_for_status(AgentStatus::NeedsYou);

    agent.press_control_c();

    agent.wait_for_status(AgentStatus::Stopped);
}

#[test]
fn newly_published_rules_are_used_at_once() {
    let rules = "id = 'claude'\nversion = '2999.1'\n[[rules]]\nid = 'any'\nstate = 'working'\ncontains = ['Do you want']";
    let agent = AgentTester::start(AgentPlan {
        rule_publisher: Some(publisher_of(&[("claude.toml", rules)])),
        ..AgentPlan::default()
    });

    agent.wait_for_status(AgentStatus::Working);
}

#[test]
fn closing_a_pane_removes_its_notice() {
    let agent = AgentTester::start_pretend_claude();
    agent.wait_for_notice("the question");

    agent.engine.request(Request::ClosePane(agent.pane));

    let removed = agent.wait_for_notice("the removed notice");
    assert_eq!(removed, NoticeEvent::Removed(agent.pane));
}

#[test]
fn marking_every_notice_as_read_is_confirmed() {
    let agent = AgentTester::start_pretend_claude();
    agent.wait_for_notice("the question");

    agent
        .engine
        .request(Request::Notices(NoticeRequest::MarkAllRead));

    let answer = agent.wait_for_notice("the confirmation");
    assert_eq!(answer, NoticeEvent::AllRead);
}
