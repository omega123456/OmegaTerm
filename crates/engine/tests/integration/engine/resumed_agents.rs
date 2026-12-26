use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel::{Receiver, unbounded};
use omegaterm_engine::contract::agents::AgentId;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::PaneAgent;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::{SettingChange, SettingsRequest};
use omegaterm_engine::contract::shells::{PaneLaunch, ShellId};
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::engine::{Engine, EnginePlaces};
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};
use tempfile::TempDir;

use crate::scripts_to_run::write_program;
const LONGEST_WAIT: Duration = Duration::from_secs(10);
const PROMPT: &str = "a-private-prompt";
const START_FILE: &str = "path=($HOME/bin $path)
one() { CLAUDE_CONFIG_DIR=$HOME/one claude \"$@\" }
two() { CLAUDE_CONFIG_DIR=$HOME/two claude \"$@\" }
";
const PRETEND_CLAUDE: &str = r#"set conversation conversation-$fish_pid
test "$argv[1]" = --model; and set later $argv[3..]; or set later $argv
test "$later[1]" = --resume; and set conversation $later[2]
echo $argv >> $CLAUDE_CONFIG_DIR/starts
mkdir -p $CLAUDE_CONFIG_DIR/sessions $CLAUDE_CONFIG_DIR/projects/here
echo > $CLAUDE_CONFIG_DIR/projects/here/$conversation.jsonl
set started (date +%s)999
set numbers "\"pid\":$fish_pid,\"startedAt\":$started"
echo "{$numbers,\"sessionId\":\"$conversation\"}" > $CLAUDE_CONFIG_DIR/sessions/$fish_pid.json
read answer
"#;

struct RunningApp {
    engine: Engine,
    events: Receiver<Event>,
}

struct Change {
    pane: PaneId,
    agent: Option<PaneAgent>,
}

struct Start<'command> {
    first_command: Option<&'command str>,
    resumed_agent: Option<PaneAgent>,
}

fn prepared_home() -> TempDir {
    let home = TempDir::new().unwrap();
    for folder in ["bin", "one", "two", "project"] {
        fs::create_dir(home.path().join(folder)).unwrap();
    }
    fs::write(home.path().join(".zshrc"), START_FILE).unwrap();
    fs::write(home.path().join("pretend-claude"), PRETEND_CLAUDE).unwrap();
    let program = home.path().join("bin/claude");
    let fish = BundledFolders::of_current_program().unwrap().fish_program();
    let start = format!(
        "#!/bin/bash\nexec -a claude '{}' --no-config \"$HOME/pretend-claude\" \"$@\"\n",
        fish.display()
    );
    write_program(&program, &start);
    home
}

impl RunningApp {
    fn start(home: &Path) -> Self {
        let (sender, events) = unbounded();
        let places = EnginePlaces {
            folders: PersonalFolders::in_home(home),
            bundled: BundledFolders::of_current_program().unwrap(),
            rule_publisher: None,
        };
        let receiver = Arc::new(move |event| {
            let _ = sender.send(event);
        });
        let engine = Engine::open(places, receiver).unwrap().engine;
        Self { engine, events }
    }

    fn open_pane(&self, home: &Path, start: Start<'_>) -> PaneId {
        let pane = PaneId::unique();
        self.engine.request(Request::OpenPane {
            launch: PaneLaunch {
                pane,
                shell: ShellId::Zsh,
                folder: home.join("project"),
                first_command: start.first_command.map(str::to_owned),
                resumed_agent: start.resumed_agent,
                is_agent_wanted_now: false,
            },
            size: PaneSize {
                columns: 100,
                rows: 30,
            },
        });
        pane
    }

    fn run(&self, home: &Path, command: &str) -> PaneId {
        let start = Start {
            first_command: Some(command),
            resumed_agent: None,
        };
        self.open_pane(home, start)
    }

    fn resume(&self, home: &Path, agent: &PaneAgent) -> PaneId {
        let start = Start {
            first_command: None,
            resumed_agent: Some(agent.clone()),
        };
        self.open_pane(home, start)
    }

    fn next_change(&self) -> Change {
        std::iter::from_fn(|| self.events.recv_timeout(LONGEST_WAIT).ok())
            .find_map(|event| match event {
                Event::Pane {
                    pane,
                    event: PaneEvent::ResumableAgentChanged(agent),
                } => Some(Change { pane, agent }),
                _ => None,
            })
            .expect("waited in vain for the agent")
    }

    fn agent_with_conversation(&self, pane: PaneId) -> PaneAgent {
        self.agents_with_conversations([pane])[&pane].clone()
    }

    fn agents_with_conversations<const COUNT: usize>(
        &self,
        panes: [PaneId; COUNT],
    ) -> HashMap<PaneId, PaneAgent> {
        let mut found = HashMap::new();
        while panes.iter().any(|pane| !found.contains_key(pane)) {
            let change = self.next_change();
            let agent = change.agent.filter(|agent| agent.conversation.is_some());
            found.extend(agent.map(|agent| (change.pane, agent)));
        }
        found
    }
}

fn starts_of(home: &Path, login: &str) -> Vec<String> {
    let text = fs::read_to_string(home.join(login).join("starts")).unwrap_or_default();
    text.lines().map(str::to_owned).collect()
}

fn agent_of_login(login: &str, conversation: &str) -> PaneAgent {
    PaneAgent {
        agent: AgentId("claude".into()),
        launcher: format!("{login} --model opus"),
        conversation: Some(conversation.into()),
        login_folder: None,
        background_session: None,
    }
}

#[test]
fn two_agents_in_one_folder_are_remembered_with_their_own_login_and_conversation() {
    let home = prepared_home();
    let home = home.path();
    let app = RunningApp::start(home);
    let first = app.run(home, &format!("one --model opus {PROMPT}"));
    let second = app.run(home, &format!("two {PROMPT}"));

    let agents = app.agents_with_conversations([first, second]);

    assert_eq!(agents[&first].launcher, "one --model opus");
    assert_eq!(agents[&second].launcher, "two");
    assert_ne!(agents[&first].conversation, agents[&second].conversation);
}

#[test]
fn two_agents_in_one_folder_get_their_own_login_and_conversation_back() {
    let home = prepared_home();
    let home = home.path();
    let app = RunningApp::start(home);
    let one = agent_of_login("one", "earlier-1");
    let two = agent_of_login("two", "earlier-2");

    let first = app.resume(home, &one);
    let second = app.resume(home, &two);

    let agents = app.agents_with_conversations([first, second]);
    assert_eq!(agents[&first], one);
    assert_eq!(agents[&second], two);
    assert_eq!(starts_of(home, "one"), ["--model opus --resume earlier-1"]);
    assert_eq!(starts_of(home, "two"), ["--model opus --resume earlier-2"]);
}

#[test]
fn an_agent_starts_again_only_after_its_closed_pane_has_ended() {
    let home = prepared_home();
    let home = home.path();
    let app = RunningApp::start(home);
    let pane = app.run(home, "one");
    let agent = app.agent_with_conversation(pane);

    app.engine.request(Request::ClosePane(pane));
    app.resume(home, &agent);

    let order: Vec<Event> = std::iter::from_fn(|| app.events.recv_timeout(LONGEST_WAIT).ok())
        .take_while(|event| !is_screen_of_another_pane(event, pane))
        .collect();
    let closed = Event::Pane {
        pane,
        event: PaneEvent::Closed,
    };
    assert!(order.contains(&closed));
}

const fn is_screen_of_another_pane(event: &Event, closed: PaneId) -> bool {
    let Event::Pane {
        pane,
        event: PaneEvent::ScreenChanged(_),
    } = event
    else {
        return false;
    };
    pane.number() != closed.number()
}

#[test]
fn a_plain_shell_opens_when_resuming_is_switched_off() {
    let home = prepared_home();
    let home = home.path();
    let app = RunningApp::start(home);
    let pane = app.run(home, "one");
    let agent = app.agent_with_conversation(pane);
    let change = SettingChange::ResumeAgents(false);
    app.engine
        .request(Request::Settings(SettingsRequest::Change(change)));
    app.events
        .iter()
        .find(|event| matches!(event, Event::SettingsChanged(_)))
        .unwrap();

    let resumed = app.resume(home, &agent);

    let change = app.next_change();
    assert_eq!(change.pane, resumed);
    assert_eq!(change.agent, None);
    assert_eq!(starts_of(home, "one").len(), 1);
}
