use std::fs;
use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel::{Receiver, unbounded};
use omegaterm_engine::agents::rule_updates::Publisher;
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::{PaneId, TabId};
use omegaterm_engine::contract::input::Modifiers;
use omegaterm_engine::contract::layout::{Layout, LayoutPane, SplitTree, Tab};
use omegaterm_engine::contract::notices::{NoticeEvent, NoticeKind, NoticeRequest};
use omegaterm_engine::contract::requests::{PaneRequest, Request, VisiblePanes};
use omegaterm_engine::contract::shells::{PaneLaunch, ShellId};
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::engine::{Engine, EnginePlaces};
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};
use tempfile::TempDir;

use super::pane_tester::character_with;
use crate::agents::rule_updates::publisher_of;

const LONGEST_WAIT: Duration = Duration::from_secs(8);
const TAB_NAME: &str = "Resize bug";
const ASKING_SCREEN: &str = include_str!("../agents/screens/claude-asking.txt");
const PRETEND_CLAUDE: &str = "cat screen.txt\nread answer\nexit 3\n";
const START_AS_CLAUDE: &str = "(exec -a claude /bin/sh pretend-claude)";
const ROOM_FOR_THE_SCREEN: PaneSize = PaneSize {
    columns: 120,
    rows: 40,
};

struct AgentTester {
    engine: Engine,
    events: Receiver<Event>,
    pane: PaneId,
    _home: TempDir,
}

impl AgentTester {
    fn start_pretend_claude() -> Self {
        Self::start_with(None)
    }

    fn start_with(rule_publisher: Option<Publisher>) -> Self {
        let home = TempDir::new().unwrap();
        fs::write(home.path().join("screen.txt"), ASKING_SCREEN).unwrap();
        fs::write(home.path().join("pretend-claude"), PRETEND_CLAUDE).unwrap();
        let (sender, events) = unbounded();
        let places = EnginePlaces {
            folders: PersonalFolders::in_home(home.path()),
            bundled: BundledFolders::of_current_program().unwrap(),
            rule_publisher,
        };
        let receiver = Arc::new(move |event| {
            let _ = sender.send(event);
        });
        let engine = Engine::open(places, receiver).unwrap().engine;
        let pane = PaneId::unique();
        let launch = PaneLaunch {
            pane,
            shell: ShellId::Zsh,
            folder: home.path().into(),
            first_command: Some(START_AS_CLAUDE.into()),
        };
        engine.request(Request::SaveLayout(layout_with(&launch)));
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

fn layout_with(launch: &PaneLaunch) -> Layout {
    let pane = LayoutPane {
        id: launch.pane,
        shell: launch.shell.clone(),
        folder: launch.folder.clone(),
    };
    Layout {
        tabs: vec![Tab {
            id: TabId::unique(),
            name: TAB_NAME.into(),
            icon: None,
            group: None,
            lists_panes: false,
            focused_pane: launch.pane,
            zoomed_pane: None,
            colors: Default::default(),
            splits: SplitTree::Pane(pane),
        }],
        ..Layout::default()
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

    agent.show_pane();
    let seen = agent.wait_for_notice("the read notice");
    assert_eq!(seen, NoticeEvent::Read(agent.pane));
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
    let agent = AgentTester::start_with(Some(publisher_of(&[("claude.toml", rules)])));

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
