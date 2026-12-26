use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use omegaterm_engine::agents::login::Login;
use omegaterm_engine::agents::programs::RunningProgram;
use omegaterm_engine::agents::resumable::{AgentLogin, ConversationPlaces};
use omegaterm_engine::contract::agents::{AgentId, AgentStatus, PaneFacts};
use omegaterm_engine::contract::background_agents::{BackgroundAgent, BackgroundStarter};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::PaneAgent;
use omegaterm_engine::contract::shells::ShellId;
use tempfile::TempDir;

use super::stage::{LOOK_TIME, Stage, program};

const STARTED: u64 = 1_700_000_000;
const STARTER: u32 = 200;
const VIEWER: u32 = 201;
const WORKER: u32 = 300;
const SECOND_WORKER: u32 = 301;
const VIEWER_SHELL: u32 = 101;
const VIEWER_PANE: u64 = 2;
const PRIVATE_PROMPT: &str = "a-private-prompt";

struct Office {
    stage: Stage,
    home: TempDir,
}

#[derive(Clone, Copy)]
struct Worker<'record> {
    program: u32,
    job: &'record str,
    conversation: &'record str,
    starter: &'record str,
}

const FIRST: Worker<'static> = Worker {
    program: WORKER,
    job: "job-1",
    conversation: "worker-1",
    starter: "boss",
};
const SECOND: Worker<'static> = Worker {
    program: SECOND_WORKER,
    job: "job-2",
    conversation: "worker-2",
    starter: "worker-1",
};

fn at_second(second: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(second)
}

fn running(command_line: &[&str], id: u32) -> RunningProgram {
    RunningProgram {
        id,
        started: STARTED,
        ..program(command_line)
    }
}

fn write(file: &Path, text: &str) {
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

fn write_record(login: &Path, worker: Worker<'_>) {
    let Worker {
        program,
        job,
        conversation,
        ..
    } = worker;
    let text = format!(
        r#"{{"pid":{program},"sessionId":"{conversation}","startedAt":{STARTED}500,"kind":"bg",
        "jobId":"{job}","name":"Fix the tests","cwd":"/code/shop","status":"busy"}}"#
    );
    write(&login.join(format!("sessions/{program}.json")), &text);
}

fn transcript(login: &Path, conversation: &str) -> PathBuf {
    login.join(format!("projects/-code-shop/{conversation}.jsonl"))
}

fn write_link(login: &Path, worker: Worker<'_>) {
    let Worker {
        conversation,
        starter,
        ..
    } = worker;
    let text = format!(
        "{{\"type\":\"custom-title\",\"customTitle\":\"{PRIVATE_PROMPT}\"}}\n\
         {{\"type\":\"other\",\"sessions\":3}}\n\
         {{\"type\":\"derived-from\",\"v\":1,\"sessions\":[{{\"id\":\"{starter}\",\"via\":\"launch\"}}]}}\n"
    );
    write(&transcript(login, conversation), &text);
}

fn write_state(login: &Path, state: &str) {
    let text = format!(r#"{{"state":"{state}","intent":"{PRIVATE_PROMPT}"}}"#);
    write(&login.join("jobs/job-1/state.json"), &text);
}

fn say_conversation(login: &Path, conversation: &str) {
    let text = format!(
        r#"{{"pid":{STARTER},"sessionId":"{conversation}","startedAt":{STARTED}500,"kind":"interactive"}}"#
    );
    write(&login.join(format!("sessions/{STARTER}.json")), &text);
    write(&transcript(login, conversation), "");
}

impl Office {
    fn closed() -> Self {
        let home = TempDir::new().unwrap();
        let mut stage = Stage::new();
        stage.facts.shell = Some(ShellId::Zsh);
        stage.clock = at_second(STARTED);
        stage.set_variables(&[]);
        stage.tracker.remember_conversations(ConversationPlaces {
            home: home.path().into(),
            reports: home.path().join("reports"),
        });
        Self { stage, home }
    }

    fn with_boss() -> Self {
        let mut office = Self::closed();
        say_conversation(&office.usual_login(), "boss");
        office.start_boss();
        office
    }

    fn start_boss(&mut self) {
        self.stage.facts.command.text = Some("claude".into());
        self.stage
            .start_programs(vec![running(&["claude"], STARTER)]);
        self.stage.wait(LOOK_TIME);
    }

    fn usual_login(&self) -> PathBuf {
        self.home.path().join(".claude")
    }

    fn login(&self, name: &str) -> PathBuf {
        self.home.path().join("accounts").join(name)
    }

    fn start(&mut self, login: &Path, worker: Worker<'_>) {
        write_link(login, worker);
        write_record(login, worker);
        self.stage.start_in_background(worker.program, STARTED);
        self.stage.wait(LOOK_TIME);
    }

    fn start_first(&mut self) {
        let login = self.usual_login();
        self.start(&login, FIRST);
    }

    fn view_first(&mut self) -> PaneId {
        let pane = PaneId::from_number(VIEWER_PANE);
        let mut facts = PaneFacts::new(pane);
        facts.processes.shell = Some(VIEWER_SHELL);
        facts.command.running_since = Some(self.stage.now());
        let viewer = running(&["claude", "attach", FIRST.job], VIEWER);
        self.stage.start_in_other_pane(facts, vec![viewer]);
        self.stage.wait(LOOK_TIME * 2);
        pane
    }

    fn waiting(&self) -> &[BackgroundAgent] {
        self.stage
            .background_agents
            .last()
            .map_or(&[], Vec::as_slice)
    }

    fn waiting_jobs(&self) -> Vec<&str> {
        self.waiting()
            .iter()
            .map(|agent| agent.id.session.as_str())
            .collect()
    }

    fn boss_pane(&self) -> BackgroundStarter {
        BackgroundStarter::Pane(self.stage.facts.pane)
    }
}

#[test]
fn an_agent_started_by_a_pane_is_offered_with_everything_needed_to_open_it() {
    let mut office = Office::with_boss();
    assert!(office.waiting().is_empty());

    office.start_first();

    let [agent] = office.waiting() else {
        panic!("one agent must be offered");
    };
    assert_eq!(agent.name, "Fix the tests");
    assert_eq!(agent.folder, Path::new("/code/shop"));
    assert_eq!(agent.starter, office.boss_pane());
    assert_eq!(agent.status, AgentStatus::Working);
    assert_eq!(agent.description.name, "Claude Code");
    assert!(agent.is_new);
    let attached = PaneAgent {
        agent: AgentId("claude".into()),
        launcher: "claude".into(),
        conversation: Some("worker-1".into()),
        login_folder: None,
        background_session: Some("job-1".into()),
    };
    assert_eq!(agent.attached, attached);
    assert_eq!(attached.background_agent().as_ref(), Some(&agent.id));
}

#[test]
fn an_agent_of_another_login_beside_a_known_one_is_offered_with_that_login() {
    let mut office = Office::closed();
    let personal = office.login("personal");
    let work = office.login("work");
    say_conversation(&personal, "boss");
    write(&work.join("sessions/1.json"), "");
    office
        .stage
        .set_variables(&[("CLAUDE_CONFIG_DIR", &personal.to_string_lossy())]);
    office.start_boss();

    office.start(&work, FIRST);

    let [agent] = office.waiting() else {
        panic!("one agent must be offered");
    };
    assert_eq!(agent.id.login_folder, Some(work));
}

#[test]
fn an_agent_of_a_remembered_login_is_found() {
    let mut office = Office::with_boss();
    let work = office.login("work");
    let remembered = AgentLogin {
        agent: AgentId("claude".into()),
        login: Login {
            folder: work.clone(),
            is_default: false,
        },
    };
    office
        .stage
        .tracker
        .look_for_background_agents_in(&[remembered]);

    office.start(&work, FIRST);

    assert_eq!(office.waiting_jobs(), ["job-1"]);
}

#[test]
fn an_agent_with_an_unknown_starter_is_never_offered() {
    let mut office = Office::with_boss();
    let login = office.usual_login();
    let stranger = Worker {
        starter: "somebody-else",
        ..FIRST
    };

    office.start(&login, stranger);
    write(&transcript(&login, "worker-2"), "{\"type\":\"mode\"}\n");
    write_record(&login, SECOND);
    office.stage.start_in_background(SECOND.program, STARTED);
    office.stage.wait(LOOK_TIME * 20);

    assert!(office.stage.background_agents.is_empty());
}

#[test]
fn the_starter_is_found_when_its_record_appears_a_little_later() {
    let mut office = Office::with_boss();
    let login = office.usual_login();
    write_record(&login, FIRST);
    office.stage.start_in_background(FIRST.program, STARTED);
    office.stage.wait(LOOK_TIME * 3);
    assert!(office.waiting().is_empty());
    let half = "{\"type\":\"derived-from\",\"sessions\":[{\"id\":\"bo";
    write(&transcript(&login, "worker-1"), half);
    office.stage.wait(LOOK_TIME);
    assert!(office.waiting().is_empty());

    write_link(&login, FIRST);
    office.stage.wait(LOOK_TIME);

    assert_eq!(office.waiting_jobs(), ["job-1"]);
}

#[test]
fn damaged_and_foreign_records_are_passed_over() {
    let mut office = Office::with_boss();
    let login = office.usual_login();
    write(&login.join("sessions/1.json"), "{\"pid\":");
    write(&login.join("sessions/notes.txt"), "hello");
    let unsafe_job = Worker {
        job: "a;b",
        ..SECOND
    };
    office.start(&login, unsafe_job);

    office.start_first();

    assert_eq!(office.waiting_jobs(), ["job-1"]);
}

#[test]
fn an_agent_is_still_linked_after_its_starter_began_a_new_conversation() {
    let mut office = Office::with_boss();
    say_conversation(&office.usual_login(), "fresh");
    office.stage.wait(LOOK_TIME);

    office.start_first();

    assert_eq!(office.waiting()[0].starter, office.boss_pane());
}

#[test]
fn an_agent_started_by_an_agent_leads_up_to_the_pane() {
    let mut office = Office::with_boss();
    let login = office.usual_login();

    office.start_first();
    office.start(&login, SECOND);

    let starters: Vec<BackgroundStarter> =
        office.waiting().iter().map(|agent| agent.starter).collect();
    assert_eq!(office.waiting_jobs(), ["job-1", "job-2"]);
    assert_eq!(starters, [office.boss_pane(); 2]);
}

#[test]
fn an_agent_started_by_an_open_agent_belongs_to_the_pane_of_that_agent() {
    let mut office = Office::with_boss();
    let login = office.usual_login();
    office.start_first();
    let viewer = office.view_first();

    office.start(&login, SECOND);

    let [agent] = office.waiting() else {
        panic!("only the second agent must be offered");
    };
    assert_eq!(agent.starter, BackgroundStarter::Pane(viewer));
}

#[test]
fn an_agent_is_not_offered_while_a_pane_shows_it() {
    let mut office = Office::with_boss();
    office.start_first();

    office.view_first();
    assert!(office.waiting().is_empty());

    office.stage.other_panes.clear();
    office.stage.wait(LOOK_TIME * 2);
    assert_eq!(office.waiting_jobs(), ["job-1"]);
}

#[test]
fn an_agent_stays_when_the_pane_of_its_starter_is_closed() {
    let mut office = Office::with_boss();
    office.start_first();

    office.stage.close_pane();
    office.stage.wait_without_pane(LOOK_TIME);

    assert_eq!(office.waiting()[0].starter, BackgroundStarter::ClosedPane);
}

#[test]
fn an_agent_leaves_the_list_when_it_ends_although_no_pane_is_busy() {
    let mut office = Office::with_boss();
    office.start_first();
    office.stage.end_command(0);
    office.stage.wait(LOOK_TIME * 2);
    assert_eq!(office.waiting_jobs(), ["job-1"]);

    office.stage.end_in_background(FIRST.program);
    office.stage.wait(LOOK_TIME);

    assert!(office.waiting().is_empty());
    assert!(office.stage.becomes_quiet_within(2));
}

#[test]
fn the_state_of_an_agent_is_followed() {
    let mut office = Office::with_boss();
    let login = office.usual_login();
    office.start_first();

    for (state, status) in [
        ("blocked", AgentStatus::NeedsYou),
        ("done", AgentStatus::Done),
        ("failed", AgentStatus::Failed),
        ("stopped", AgentStatus::Stopped),
        ("working", AgentStatus::Working),
    ] {
        write_state(&login, state);
        office.stage.wait(LOOK_TIME);
        assert_eq!(office.waiting()[0].status, status, "{state}");
    }
    let everything = format!("{:?}", office.stage.background_agents);
    assert!(!everything.contains(PRIVATE_PROMPT));
}

#[test]
fn an_agent_that_ran_before_omegaterm_started_is_not_new() {
    let mut office = Office::closed();
    office.stage.clock = at_second(STARTED + 60);
    say_conversation(&office.usual_login(), "boss");
    office.start_boss();

    office.start_first();

    assert!(!office.waiting()[0].is_new);
}

#[test]
fn a_record_of_an_earlier_program_with_the_same_number_is_not_offered() {
    let mut office = Office::with_boss();
    let login = office.usual_login();
    write_link(&login, FIRST);
    write_record(&login, FIRST);

    office
        .stage
        .start_in_background(FIRST.program, STARTED + 60);
    office.stage.wait(LOOK_TIME);

    assert!(office.waiting().is_empty());
}

#[test]
fn nothing_is_looked_up_without_an_agent_in_a_pane() {
    let mut office = Office::closed();
    office.stage.start_command("vim");

    office.start_first();

    assert!(office.stage.background_agents.is_empty());
}
