use std::fs;
use std::path::{Path, PathBuf};

use omegaterm_engine::agents::conversations::hook_reports::{ConversationReport, HookReports};
use omegaterm_engine::agents::conversations::is_usable;
use omegaterm_engine::agents::programs::RunningProgram;
use omegaterm_engine::agents::resumable::ConversationPlaces;
use omegaterm_engine::contract::agents::AgentId;
use omegaterm_engine::contract::layout::PaneAgent;
use omegaterm_engine::contract::shells::ShellId;
use tempfile::TempDir;

use super::stage::{LOOK_TIME, Stage, built_in_catalogue, program};

const PROGRAM: u32 = 200;
const CHILD: u32 = 201;
const STARTED: u64 = 1_700_000_000;

struct Resuming {
    stage: Stage,
    home: TempDir,
}

fn running(command_line: &[&str], id: u32) -> RunningProgram {
    RunningProgram {
        id,
        started: STARTED,
        ..program(command_line)
    }
}

impl Resuming {
    fn new() -> Self {
        let home = TempDir::new().unwrap();
        let mut stage = Stage::new();
        stage.facts.shell = Some(ShellId::Zsh);
        stage.tracker.remember_conversations(ConversationPlaces {
            home: home.path().into(),
            reports: home.path().join("reports"),
        });
        fs::create_dir(home.path().join("reports")).unwrap();
        let this = Self { stage, home };
        this.stage.set_variables(&[]);
        this
    }

    fn run(&mut self, text: &str, programs: Vec<RunningProgram>) {
        self.stage.facts.command.text = Some(text.into());
        self.stage.start_programs(programs);
        self.stage.wait(LOOK_TIME);
    }

    fn run_claude(&mut self, text: &str) {
        self.run(text, vec![running(&["claude"], PROGRAM)]);
    }

    fn agent(&self) -> Option<&PaneAgent> {
        self.stage.resumable.last().unwrap().as_ref()
    }

    fn login_folder(&self, name: &str) -> PathBuf {
        self.home.path().join(name)
    }

    fn report(&self, report: &ConversationReport) {
        HookReports::in_folder(self.home.path().join("reports"))
            .keep(report)
            .unwrap();
    }
}

fn record(login_folder: &Path, conversation: &str) {
    record_started_at(login_folder, conversation, STARTED);
}

fn record_started_at(login_folder: &Path, conversation: &str, second: u64) {
    let sessions = login_folder.join("sessions");
    fs::create_dir_all(&sessions).unwrap();
    let milliseconds = second * 1000 + 5;
    let text = format!(
        r#"{{"pid":{PROGRAM},"sessionId":"{conversation}","startedAt":{milliseconds},"more":1}}"#
    );
    fs::write(sessions.join(format!("{PROGRAM}.json")), text).unwrap();
}

fn use_conversation(login_folder: &Path, conversation: &str) {
    let project = login_folder.join("projects/-some-project");
    fs::create_dir_all(&project).unwrap();
    fs::write(project.join(format!("{conversation}.jsonl")), "").unwrap();
}

fn claude(launcher: &str, conversation: Option<&str>) -> PaneAgent {
    agent("claude", launcher, conversation)
}

fn agent(id: &str, launcher: &str, conversation: Option<&str>) -> PaneAgent {
    PaneAgent {
        agent: AgentId(id.into()),
        launcher: launcher.into(),
        conversation: conversation.map(str::to_owned),
        login_folder: None,
        background_session: None,
    }
}

fn codex_report(program: u32) -> ConversationReport {
    ConversationReport {
        agent: AgentId("codex".into()),
        conversation: Some("codex-1".into()),
        folder: None,
        program,
        program_started: STARTED,
    }
}

#[test]
fn claude_is_remembered_with_the_conversation_of_its_own_record() {
    let mut resuming = Resuming::new();
    let login = resuming.login_folder(".claude");
    record(&login, "one");
    use_conversation(&login, "one");

    resuming.run_claude("claude 'a private prompt'");
    assert_eq!(resuming.agent(), Some(&claude("claude", Some("one"))));

    record(&login, "two");
    resuming.stage.wait(LOOK_TIME);
    assert_eq!(resuming.agent(), Some(&claude("claude", None)));

    use_conversation(&login, "two");
    resuming.stage.wait(LOOK_TIME);
    assert_eq!(resuming.agent(), Some(&claude("claude", Some("two"))));
}

#[test]
fn the_record_is_read_from_the_login_folder_of_the_running_agent() {
    let mut resuming = Resuming::new();
    let personal = resuming.login_folder("personal");
    record(&resuming.login_folder(".claude"), "work");
    record(&personal, "private");
    use_conversation(&resuming.login_folder(".claude"), "work");
    use_conversation(&personal, "private");
    resuming
        .stage
        .set_variables(&[("CLAUDE_CONFIG_DIR", &personal.to_string_lossy())]);

    resuming.run_claude("claude-personal");

    let expected = claude("claude-personal", Some("private"));
    assert_eq!(resuming.agent(), Some(&expected));
}

#[test]
fn a_record_of_an_earlier_program_with_the_same_number_is_not_used() {
    let mut resuming = Resuming::new();
    let login = resuming.login_folder(".claude");
    record_started_at(&login, "old", STARTED - 60);
    use_conversation(&login, "old");

    resuming.run_claude("claude");

    assert_eq!(resuming.agent(), Some(&claude("claude", None)));
}

#[test]
fn an_unclear_command_is_remembered_only_for_the_usual_login() {
    let mut usual = Resuming::new();
    usual.run_claude("cat notes | claude");
    assert_eq!(usual.agent(), Some(&claude("claude", None)));

    let mut other = Resuming::new();
    other
        .stage
        .set_variables(&[("CLAUDE_CONFIG_DIR", "/somewhere/else")]);
    other.run_claude("cat notes | claude");
    assert_eq!(other.agent(), None);

    let mut unknown = Resuming::new();
    unknown.stage.hide_variables();
    unknown.run_claude("cat notes | claude");
    assert_eq!(unknown.agent(), None);
}

#[test]
fn an_agent_inside_another_shell_is_not_started_with_that_shells_command() {
    let mut resuming = Resuming::new();
    let inside = RunningProgram {
        parent: Some(150),
        ..running(&["claude"], PROGRAM)
    };
    resuming.run("nix-shell", vec![inside]);

    assert_eq!(resuming.agent(), Some(&claude("claude", None)));
}

fn started_through(ancestor: &[&str]) -> Option<PaneAgent> {
    const ANCESTOR: u32 = 199;
    let mut resuming = Resuming::new();
    let inside = RunningProgram {
        parent: Some(ANCESTOR),
        ..running(&["claude"], PROGRAM)
    };
    let programs = vec![running(ancestor, ANCESTOR), inside];
    resuming.run("my-claude hello", programs);
    resuming.agent().cloned()
}

#[test]
fn a_wrapper_script_is_kept_but_a_command_that_opened_another_shell_is_not() {
    let through_script = started_through(&["bash", "/home/bin/my-claude"]);
    assert_eq!(through_script, Some(claude("my-claude", None)));

    let inside_shell = started_through(&["zsh"]);
    assert_eq!(inside_shell, Some(claude("claude", None)));
}

#[test]
fn a_login_folder_is_found_from_the_variables_of_the_agent() {
    let home = Path::new("/home/someone");
    let login_of = |agent: &str, name: &str, value: &str| {
        let variables = [(name.to_owned(), value.to_owned())].into();
        let id = AgentId(agent.into());
        let catalogue = built_in_catalogue();
        let rules = catalogue.resume_rules(&id).unwrap();
        rules.login.login_with(&variables, home)
    };

    let own = login_of("codex", "CODEX_HOME", "~/work");
    assert_eq!(own.folder, home.join("work"));
    assert!(!own.is_default);
    let inside = login_of("kilo", "XDG_CONFIG_HOME", "/settings");
    assert_eq!(inside.folder, Path::new("/settings/kilo"));
    let empty = login_of("codex", "CODEX_HOME", "");
    assert_eq!(empty.folder, home.join(".codex"));
    assert!(empty.is_default);
}

#[test]
fn a_hook_report_of_any_program_of_the_agent_counts() {
    let mut resuming = Resuming::new();
    let programs = vec![
        running(&["node", "/bin/codex"], PROGRAM),
        running(&["codex"], CHILD),
    ];
    resuming.report(&codex_report(CHILD));

    resuming.run("codex --model o3 hi", programs);

    let expected = agent("codex", "codex --model o3", Some("codex-1"));
    assert_eq!(resuming.agent(), Some(&expected));
}

#[test]
fn a_hook_report_about_another_program_is_not_used() {
    let mut resuming = Resuming::new();
    resuming.report(&ConversationReport {
        program_started: STARTED - 1,
        ..codex_report(PROGRAM)
    });

    resuming.run("codex", vec![running(&["codex"], PROGRAM)]);

    assert_eq!(resuming.agent(), Some(&agent("codex", "codex", None)));
}

#[test]
fn a_resumed_conversation_is_kept_until_the_hook_reports_another() {
    let mut resuming = Resuming::new();

    resuming.run("codex resume earlier-1", vec![running(&["codex"], PROGRAM)]);
    let earlier = agent("codex", "codex", Some("earlier-1"));
    assert_eq!(resuming.agent(), Some(&earlier));

    resuming.report(&codex_report(PROGRAM));
    resuming.stage.wait(LOOK_TIME);
    let reported = agent("codex", "codex", Some("codex-1"));
    assert_eq!(resuming.agent(), Some(&reported));
}

#[test]
fn an_agent_that_ends_is_forgotten() {
    let mut resuming = Resuming::new();
    resuming.run_claude("claude");
    assert!(resuming.agent().is_some());

    resuming.stage.end_command(0);
    assert_eq!(resuming.agent(), None);
}

#[test]
fn nothing_is_reported_before_the_first_command_has_ended() {
    let mut resuming = Resuming::new();
    resuming.stage.wait(LOOK_TIME);
    assert!(resuming.stage.resumable.is_empty());

    resuming.run("vim", vec![running(&["vim"], PROGRAM)]);
    assert!(resuming.stage.resumable.is_empty());

    resuming.stage.end_command(0);
    assert_eq!(resuming.stage.resumable, [None]);
}

#[test]
fn the_command_to_resume_fits_each_agent() {
    let catalogue = built_in_catalogue();
    let command = |id: &str, launcher: &str, conversation: &str| {
        catalogue
            .command_to_resume(&agent(id, launcher, Some(conversation)))
            .unwrap()
    };

    assert_eq!(
        command("claude", "claude-personal", "a1"),
        "claude-personal --resume a1"
    );
    assert_eq!(command("codex", "codex", "a1"), "codex resume a1");
    assert_eq!(command("copilot", "copilot", "a1"), "copilot --resume=a1");
    assert_eq!(command("letta", "letta", "c1"), "letta --conversation c1");
    assert_eq!(
        command("letta", "letta", "default:agent-1"),
        "letta --conversation default --agent agent-1"
    );
    assert_eq!(command("pi", "pi-personal", "; rm -rf"), "pi-personal");
}

#[test]
fn every_agent_can_be_resumed() {
    let catalogue = built_in_catalogue();
    for description in catalogue.descriptions() {
        let id = &description.id;
        assert!(catalogue.resume_rules(id).is_some(), "{}", id.0);
        let program = catalogue.program_to_resume(id).unwrap();
        let started = agent(&id.0, &program, Some("a1"));
        let command = catalogue.command_to_resume(&started).unwrap();
        assert!(command.contains("a1"), "{command}");
    }
}

#[test]
fn a_conversation_needs_no_quoting_in_any_shell() {
    assert!(is_usable("f870c873-a050-4897-9503-f8f7257375ac"));
    assert!(is_usable("default:agent_1.2"));
    for conversation in ["", "-c", "a b", "a;b", "$(a)", "a/b", "é", &"a".repeat(201)] {
        assert!(!is_usable(conversation), "{conversation}");
    }
}

fn background_agent(folder: &str) -> PaneAgent {
    PaneAgent {
        login_folder: Some(folder.into()),
        background_session: Some("job-1".into()),
        ..claude("claude", None)
    }
}

#[test]
fn the_command_to_attach_sets_the_login_folder_for_itself_only() {
    let catalogue = built_in_catalogue();
    let command = |agent: &PaneAgent, shell: ShellId| catalogue.command_to_start(agent, &shell);
    let odd = background_agent("/it's here");
    let usual = PaneAgent {
        login_folder: None,
        ..odd.clone()
    };

    let in_zsh = r" env CLAUDE_CONFIG_DIR='/it'\''s here' claude attach job-1";
    assert_eq!(command(&odd, ShellId::Zsh).as_deref(), Some(in_zsh));
    let usual_in_zsh = " env -u CLAUDE_CONFIG_DIR claude attach job-1";
    assert_eq!(command(&usual, ShellId::Zsh).as_deref(), Some(usual_in_zsh));

    let in_power_shell = " & { $before = $env:CLAUDE_CONFIG_DIR; \
        try { $env:CLAUDE_CONFIG_DIR = '/it''s here'; claude attach job-1 } \
        finally { $env:CLAUDE_CONFIG_DIR = $before } }";
    let shown = command(&odd, ShellId::PowerShell);
    assert_eq!(shown.as_deref(), Some(in_power_shell));
    let usual_in_power_shell = command(&usual, ShellId::PowerShell7).unwrap();
    assert!(usual_in_power_shell.contains("$env:CLAUDE_CONFIG_DIR = $null;"));

    let in_cmd = r#" cmd /s /c "set "CLAUDE_CONFIG_DIR=/it's here" & claude attach job-1""#;
    assert_eq!(command(&odd, ShellId::Cmd).as_deref(), Some(in_cmd));
    let usual_in_cmd = r#" cmd /s /c "set "CLAUDE_CONFIG_DIR=" & claude attach job-1""#;
    assert_eq!(command(&usual, ShellId::Cmd).as_deref(), Some(usual_in_cmd));
}

#[test]
fn a_login_folder_or_session_that_could_do_harm_starts_nothing() {
    let catalogue = built_in_catalogue();
    let command = |agent: &PaneAgent, shell: ShellId| catalogue.command_to_start(agent, &shell);

    let changed_by_cmd = background_agent("/%PATH%");
    assert_eq!(command(&changed_by_cmd, ShellId::Cmd), None);
    let two_lines = background_agent("/one\ntwo");
    assert_eq!(command(&two_lines, ShellId::Zsh), None);
    let odd_session = PaneAgent {
        background_session: Some("a; b".into()),
        ..background_agent("/one")
    };
    assert_eq!(command(&odd_session, ShellId::Zsh), None);
}
