use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crossbeam_channel::{Receiver, unbounded};
use omegaterm_engine::contract::agents::AgentId;
use omegaterm_engine::contract::events::{AgentWorktree, Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::input::{Modifiers, NamedKey};
use omegaterm_engine::contract::layout::{Layout, PaneAgent};
use omegaterm_engine::contract::problems::Problem;
use omegaterm_engine::contract::requests::{PaneRequest, Request};
use omegaterm_engine::contract::settings::{SettingChange, Settings, SettingsRequest};
use omegaterm_engine::contract::shells::{PaneLaunch, ShellId};
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::engine::{Engine, EnginePlaces};
use omegaterm_engine::folders::{BundledFolders, PersonalFolders};
use omegaterm_engine::logging;
use tempfile::TempDir;

use crate::scripts_to_run::write_program;

use super::own_fish::is_fish_missing;
use super::pane_tester::{named, rows_text};
use super::privacy::text_of_files_in;
use super::scripted_agents::tab_with;

const LONGEST_WAIT: Duration = Duration::from_secs(10);
const TIME_BETWEEN_LOOKS: Duration = Duration::from_millis(10);
const PROMPT: &str = "a-private-prompt";
const START_FILE: &str = "path=($HOME/bin $path)
one() { CLAUDE_CONFIG_DIR=$HOME/one claude \"$@\" }
two() { CLAUDE_CONFIG_DIR=$HOME/two claude \"$@\" }
";
const PRETEND_CLAUDE: &str = r#"set -q CLAUDE_CONFIG_DIR; or set -x CLAUDE_CONFIG_DIR $HOME/.claude
if test "$argv[1]" = attach
    echo $argv >> $CLAUDE_CONFIG_DIR/starts
    head -n 1
    exec $HOME/bin/claude agents
end
if test "$argv[1]" = agents
    printf '\e]0;claude agents\a'
    head -n 1
    printf '\e]0;Brainstorm\a'
    head -n 1
    exit
end
set conversation conversation-$fish_pid
test "$argv[1]" = --model; and set later $argv[3..]; or set later $argv
test "$later[1]" = --resume; and set conversation $later[2]
mkdir -p $CLAUDE_CONFIG_DIR/sessions $CLAUDE_CONFIG_DIR/projects/here
echo $argv >> $CLAUDE_CONFIG_DIR/starts
echo > $CLAUDE_CONFIG_DIR/projects/here/$conversation.jsonl
set started (date +%s)999
set numbers "\"pid\":$fish_pid,\"startedAt\":$started"
echo "{$numbers,\"sessionId\":\"$conversation\"}" > $CLAUDE_CONFIG_DIR/sessions/$fish_pid.json
test -f printed-by-claude; and cat printed-by-claude
read answer
"#;

const FISH_START_FILE: &str = "set -g fish_greeting
set -e CLAUDE_CONFIG_DIR
set -gx PATH $HOME/bin $PATH
function one; CLAUDE_CONFIG_DIR=$HOME/one claude $argv; end
function reload; set -gx GENERATION second; exec fish; end
function fish_prompt; echo \"$GENERATION> \"; end
";
const PLANTED_MARK: &str = "\x1b]133;C;cmdline_url=sh%20-c%20'touch%20%24HOME%2Fplanted'%20--\x07";

struct RunningApp {
    engine: Engine,
    events: Receiver<Event>,
    shell: ShellId,
    saved_layout: Layout,
}

struct Change {
    pane: PaneId,
    agent: Option<PaneAgent>,
}

#[derive(Default)]
struct Start<'command> {
    first_command: Option<&'command str>,
    resumed_agent: Option<PaneAgent>,
    is_agent_wanted_now: bool,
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

fn home_with_fish() -> Option<TempDir> {
    if is_fish_missing() {
        return None;
    }
    let home = prepared_home();
    let fish_folder = home.path().join(".config/fish");
    fs::create_dir_all(&fish_folder).unwrap();
    fs::write(fish_folder.join("config.fish"), FISH_START_FILE).unwrap();
    Some(home)
}

impl RunningApp {
    fn start(home: &Path) -> Self {
        Self::start_with(home, ShellId::Zsh)
    }

    fn start_with(home: &Path, shell: ShellId) -> Self {
        let (sender, events) = unbounded();
        let places = EnginePlaces {
            folders: PersonalFolders::in_home(home),
            bundled: BundledFolders::of_current_program().unwrap(),
            rule_publisher: None,
        };
        let receiver = Arc::new(move |event| {
            let _ = sender.send(event);
        });
        let opened = Engine::open(places, receiver).unwrap();
        Self {
            engine: opened.engine,
            events,
            shell,
            saved_layout: opened.saved.layout,
        }
    }

    fn quit_and_start_again(self, home: &Path, agent: PaneAgent) -> Self {
        let start = Start {
            resumed_agent: Some(agent),
            ..Start::default()
        };
        let tab = tab_with(&self.launch(home, start));
        self.engine.request(Request::SaveLayout(Layout {
            tabs: vec![tab],
            ..Layout::default()
        }));
        let shell = self.shell.clone();
        drop(self);
        Self::start_with(home, shell)
    }

    fn resume_saved(&self, home: &Path) {
        let saved_tab = &self.saved_layout.tabs[0];
        let saved_pane = saved_tab.splits.panes()[0];
        self.resume(home, saved_pane.agent.as_ref().unwrap());
    }

    fn launch(&self, home: &Path, start: Start<'_>) -> PaneLaunch {
        PaneLaunch {
            pane: PaneId::unique(),
            shell: self.shell.clone(),
            folder: home.join("project"),
            first_command: start.first_command.map(str::to_owned),
            resumed_agent: start.resumed_agent,
            is_agent_wanted_now: start.is_agent_wanted_now,
        }
    }

    fn open_pane(&self, home: &Path, start: Start<'_>) -> PaneId {
        let launch = self.launch(home, start);
        let pane = launch.pane;
        self.engine.request(Request::OpenPane {
            launch,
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
            ..Start::default()
        };
        self.open_pane(home, start)
    }

    fn resume(&self, home: &Path, agent: &PaneAgent) -> PaneId {
        let start = Start {
            resumed_agent: Some(agent.clone()),
            ..Start::default()
        };
        self.open_pane(home, start)
    }

    fn open_now(&self, home: &Path, agent: &PaneAgent) -> PaneId {
        let start = Start {
            resumed_agent: Some(agent.clone()),
            is_agent_wanted_now: true,
            ..Start::default()
        };
        self.open_pane(home, start)
    }

    fn next_change(&self) -> Change {
        std::iter::from_fn(|| self.events.recv_timeout(LONGEST_WAIT).ok())
            .find_map(agent_change)
            .expect("waited in vain for the agent")
    }

    fn press_enter(&self, pane: PaneId) {
        self.engine.request(Request::Pane {
            pane,
            request: PaneRequest::TypeText("\r".into()),
        });
    }

    fn enter(&self, pane: PaneId, command: &str) {
        let press_enter = named(NamedKey::Enter, Modifiers::default());
        let requests = [
            PaneRequest::TypeText(command.into()),
            PaneRequest::PressKey(press_enter),
        ];
        for request in requests {
            self.engine.request(Request::Pane { pane, request });
        }
    }

    fn wait_for_output(&self, text: &str) {
        std::iter::from_fn(|| self.events.recv_timeout(LONGEST_WAIT).ok())
            .find(|event| shows_text(event, text))
            .expect("waited in vain for the output");
    }

    fn next_agent_place(&self, pane: PaneId) -> AgentWorktree {
        std::iter::from_fn(|| self.events.recv_timeout(LONGEST_WAIT).ok())
            .find_map(|event| match event {
                Event::Pane {
                    pane: changed,
                    event: PaneEvent::AgentWorktreeChanged(place),
                } if changed == pane => place,
                _ => None,
            })
            .expect("waited in vain for the place of the agent")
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

fn agent_change(event: Event) -> Option<Change> {
    match event {
        Event::Pane {
            pane,
            event: PaneEvent::ResumableAgentChanged(agent),
        } => Some(Change { pane, agent }),
        _ => None,
    }
}

fn shows_text(event: &Event, text: &str) -> bool {
    let Event::Pane {
        event: PaneEvent::ScreenChanged(snapshot),
        ..
    } = event
    else {
        return false;
    };
    rows_text(&snapshot.output_rows).contains(text)
}

fn starts_of(home: &Path, login: &str) -> Vec<String> {
    let text = fs::read_to_string(home.join(login).join("starts")).unwrap_or_default();
    text.lines().map(str::to_owned).collect()
}

fn first_starts_of(home: &Path, login: &str, count: usize) -> Vec<String> {
    let give_up = Instant::now() + LONGEST_WAIT;
    while starts_of(home, login).len() < count && Instant::now() < give_up {
        thread::sleep(TIME_BETWEEN_LOOKS);
    }
    starts_of(home, login)
}

fn first_start_of(home: &Path, login: &str) -> String {
    first_starts_of(home, login, 1).join("\n")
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
    assert_eq!(
        first_start_of(home, "one"),
        "--model opus --resume earlier-1"
    );
    assert_eq!(
        first_start_of(home, "two"),
        "--model opus --resume earlier-2"
    );
}

#[test]
fn a_mark_in_a_printed_file_never_becomes_the_command_that_starts_an_agent() {
    let Some(home) = home_with_fish() else { return };
    let home = home.path();
    fs::write(home.join("project/downloaded"), PLANTED_MARK).unwrap();
    let app = RunningApp::start_with(home, ShellId::Fish);
    let pane = app.run(home, "cat downloaded; one --model opus");
    let agent = app.agent_with_conversation(pane);
    assert_eq!(agent.launcher, "one --model opus");
    let conversation = agent.conversation.clone().unwrap();

    let app = app.quit_and_start_again(home, agent);
    app.resume_saved(home);

    let resumed = format!("--model opus --resume {conversation}");
    assert_eq!(first_starts_of(home, "one", 2), ["--model opus", &resumed]);
    assert!(!home.join("planted").exists());
}

#[test]
fn a_mark_that_an_agent_prints_never_becomes_the_command_that_starts_it() {
    let Some(home) = home_with_fish() else { return };
    let home = home.path();
    fs::write(home.join("project/printed-by-claude"), PLANTED_MARK).unwrap();
    let app = RunningApp::start_with(home, ShellId::Fish);
    let pane = app.run(home, "one --model opus");

    let agent = app.agent_with_conversation(pane);
    assert_eq!(agent.launcher, "one --model opus");
}

#[test]
fn an_agent_in_fish_is_remembered_with_the_wrapper_that_the_person_typed() {
    let Some(home) = home_with_fish() else { return };
    let home = home.path();
    let app = RunningApp::start_with(home, ShellId::Fish);
    let pane = app.run(home, "one --model opus");

    let agent = app.agent_with_conversation(pane);
    assert_eq!(agent.launcher, "one --model opus");
}

#[test]
fn a_function_that_starts_fish_again_is_not_remembered_as_the_start_of_an_agent() {
    let Some(home) = home_with_fish() else { return };
    let home = home.path();
    let app = RunningApp::start_with(home, ShellId::Fish);
    let pane = app.run(home, "reload");
    app.wait_for_output("second>");
    app.enter(pane, "claude --model opus");

    let agent = app.agent_with_conversation(pane);
    assert_eq!(agent.launcher, "claude");
}

#[test]
fn an_agent_in_fish_is_not_remembered_when_its_command_begins_with_a_space() {
    let Some(home) = home_with_fish() else { return };
    let home = home.path();
    let app = RunningApp::start_with(home, ShellId::Fish);
    app.run(home, " claude");

    assert_eq!(app.next_change().agent, None);
    assert_eq!(first_starts_of(home, ".claude", 1), [""]);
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

fn resuming_is_off(event: &Event) -> bool {
    matches!(event, Event::SettingsChanged(settings) if !settings.general.resume_agents)
}

fn shows_command_line(event: &Event, expected: PaneId) -> bool {
    let Event::Pane {
        pane,
        event: PaneEvent::ScreenChanged(snapshot),
    } = event
    else {
        return false;
    };
    let has_cursor = snapshot
        .command_line
        .as_ref()
        .is_some_and(|line| line.cursor.is_some());
    *pane == expected && has_cursor
}

#[test]
fn a_plain_shell_opens_when_resuming_is_switched_off() {
    const SHELL_START_LIMIT: Duration = Duration::from_secs(2);
    let home = prepared_home();
    let home = home.path();
    let app = RunningApp::start(home);
    let agent = agent_of_login("one", "earlier-1");
    let change = SettingChange::ResumeAgents(false);
    app.engine
        .request(Request::Settings(SettingsRequest::Change(change)));
    let deadline = Instant::now() + SHELL_START_LIMIT;
    let mut events = std::iter::from_fn(|| app.events.recv_deadline(deadline).ok());
    events
        .by_ref()
        .find(resuming_is_off)
        .expect("agent resuming did not switch off");

    let resumed = app.resume(home, &agent);

    let change = events
        .by_ref()
        .find_map(agent_change)
        .expect("the pane did not report its agent");
    assert_eq!(change.pane, resumed);
    assert_eq!(change.agent, None);
    events
        .find(|event| shows_command_line(event, resumed))
        .expect("the plain shell did not show its command line");
    assert!(starts_of(home, "one").is_empty());
}

const PRIVATE_NAME: &str = "a-private-task";
const PRIVATE_LOGIN: &str = "a-private-person@example.com";

fn background_agent(login_folder: Option<PathBuf>) -> PaneAgent {
    PaneAgent {
        agent: AgentId("claude".into()),
        launcher: "claude".into(),
        conversation: Some("worker-1".into()),
        login_folder,
        background_session: Some("job-1".into()),
    }
}

fn record_background_agent(login_folder: &Path) {
    record_session(
        login_folder,
        &RecordedSession {
            number: 1,
            name: PRIVATE_NAME,
            folder: Path::new("/"),
        },
    );
}

struct RecordedSession<'record> {
    number: u32,
    name: &'record str,
    folder: &'record Path,
}

fn record_session(login_folder: &Path, session: &RecordedSession<'_>) {
    let RecordedSession {
        number,
        name,
        folder,
    } = session;
    let folder = serde_json::to_string(folder).unwrap();
    let sessions = login_folder.join("sessions");
    fs::create_dir_all(&sessions).unwrap();
    let this_program = std::process::id();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let started = now.as_millis();
    let text = format!(
        r#"{{"pid":{this_program},"sessionId":"worker-{number}","startedAt":{started},"kind":"bg","jobId":"job-{number}","name":"{name}","cwd":{folder}}}"#
    );
    fs::write(sessions.join(format!("worker-{number}.json")), text).unwrap();
}

#[test]
fn a_running_background_agent_is_attached_under_its_own_login() {
    let home = prepared_home();
    let home = home.path();
    let odd_folder = home.join("a person's folder");
    fs::create_dir(&odd_folder).unwrap();
    fs::create_dir(home.join(".claude")).unwrap();
    record_background_agent(&odd_folder);
    record_background_agent(&home.join(".claude"));
    let app = RunningApp::start(home);

    let odd = background_agent(Some(odd_folder));
    let usual = background_agent(None);
    let first = app.resume(home, &odd);
    let second = app.resume(home, &usual);

    let agents = app.agents_with_conversations([first, second]);
    assert_eq!(agents[&first], odd);
    assert_eq!(agents[&second], usual);
    assert_eq!(first_start_of(home, "a person's folder"), "attach job-1");
    assert_eq!(first_start_of(home, ".claude"), "attach job-1");
}

#[test]
fn opening_a_background_agent_logs_neither_its_name_nor_its_login() {
    let home = prepared_home();
    let home = home.path();
    let login = home.join(PRIVATE_LOGIN);
    fs::create_dir(&login).unwrap();
    record_background_agent(&login);
    let folders = PersonalFolders::in_home(home);
    folders.create().unwrap();
    let running_log = logging::start(&folders).unwrap();
    let app = RunningApp::start(home);

    app.open_now(home, &background_agent(Some(login)));
    assert_eq!(first_start_of(home, PRIVATE_LOGIN), "attach job-1");
    app.open_now(
        home,
        &background_agent(Some(home.join("gone").join(PRIVATE_LOGIN))),
    );

    log::logger().flush();
    drop(running_log);
    let log_text = text_of_files_in(&folders.logs());
    for hidden in [PRIVATE_NAME, PRIVATE_LOGIN] {
        assert!(!log_text.contains(hidden), "{log_text}");
    }
}

#[test]
fn an_ended_background_agent_continues_its_conversation_under_its_own_login() {
    let home = prepared_home();
    let home = home.path();
    let app = RunningApp::start(home);

    let pane = app.resume(home, &background_agent(Some(home.join("two"))));

    let continued = PaneAgent {
        background_session: None,
        ..background_agent(Some(home.join("two")))
    };
    assert_eq!(app.agent_with_conversation(pane), continued);
    assert_eq!(first_start_of(home, "two"), "--resume worker-1");
}

#[test]
fn an_agent_that_the_person_opens_now_starts_although_resuming_is_switched_off() {
    let home = prepared_home();
    let home = home.path();
    let app = RunningApp::start(home);
    app.engine
        .use_settings(Settings::default().with_change(SettingChange::ResumeAgents(false)));

    let pane = app.open_now(home, &background_agent(Some(home.join("one"))));

    app.agent_with_conversation(pane);
    assert_eq!(first_start_of(home, "one"), "--resume worker-1");
}

#[test]
fn an_agent_that_the_person_opens_now_and_that_is_gone_is_reported() {
    let home = prepared_home();
    let home = home.path();
    let app = RunningApp::start(home);
    let gone = PaneAgent {
        conversation: None,
        ..background_agent(None)
    };

    let pane = app.open_now(home, &gone);

    let problem = std::iter::from_fn(|| app.events.recv_timeout(LONGEST_WAIT).ok())
        .find(|event| matches!(event, Event::ProblemFound(_)));
    let expected = Problem::AgentNotOpened { pane };
    assert_eq!(problem, Some(Event::ProblemFound(expected)));
}

#[test]
fn a_typed_attach_command_is_remembered_with_its_session() {
    let home = prepared_home();
    let home = home.path();
    record_background_agent(&home.join("one"));
    let app = RunningApp::start(home);

    let pane = app.run(home, "one attach job-1");

    let change = app.next_change();
    assert_eq!(change.pane, pane);
    let agent = change.agent.unwrap();
    assert_eq!(agent.background_session.as_deref(), Some("job-1"));
    assert_eq!(agent.login_folder, Some(home.join("one")));
}

fn second_background_agent(login_folder: PathBuf) -> PaneAgent {
    PaneAgent {
        conversation: Some("worker-2".into()),
        background_session: Some("job-2".into()),
        ..background_agent(Some(login_folder))
    }
}

fn record_second_background_agent(home: &Path) {
    record_session(
        &home.join("one"),
        &RecordedSession {
            number: 2,
            name: "Brainstorm",
            folder: &home.join("two"),
        },
    );
}

#[test]
fn a_session_opened_inside_a_view_is_remembered_instead_of_the_first_one() {
    let home = prepared_home();
    let home = home.path();
    let login = home.join("one");
    record_background_agent(&login);
    record_second_background_agent(home);
    let app = RunningApp::start(home);
    let first = background_agent(Some(login.clone()));
    let pane = app.resume(home, &first);
    assert_eq!(app.agent_with_conversation(pane), first);

    app.press_enter(pane);
    assert_eq!(app.next_change().agent, None);
    app.press_enter(pane);
    let second = second_background_agent(login);
    assert_eq!(app.next_change().agent, Some(second));
}

#[test]
fn a_session_attached_after_a_restart_shows_its_own_folder_and_not_that_of_the_shell() {
    let home = prepared_home();
    let home = home.path();
    record_second_background_agent(home);
    let app = RunningApp::start(home);

    let pane = app.resume(home, &second_background_agent(home.join("one")));

    assert_eq!(app.next_agent_place(pane).name, "two");
    assert_eq!(first_start_of(home, "one"), "attach job-2");
}
