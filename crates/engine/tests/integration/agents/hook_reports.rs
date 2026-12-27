use std::ffi::OsString;
use std::path::PathBuf;
use std::process;

use omegaterm_engine::agents::conversations::hook_reports::ConversationReport;
use omegaterm_engine::agents::hooks::reporter::{ClaudeSession, ReportCall, ReportScene};
use omegaterm_engine::agents::programs::{RunningProgram, programs_above};
use omegaterm_engine::contract::agents::AgentId;
use serde_json::json;

use super::stage::{built_in_catalogue, program};

const STARTED: u64 = 1_700_000_000;

fn call(words: &[&str]) -> Option<ReportCall> {
    ReportCall::from_arguments(words.iter().map(OsString::from))
}

fn above(id: u32, command_line: &[&str]) -> RunningProgram {
    RunningProgram {
        id,
        started: STARTED,
        ..program(command_line)
    }
}

fn report_from(words: &[&str], input: &str) -> Option<ConversationReport> {
    report_in_session(words, input, None)
}

fn report_in_session(
    words: &[&str],
    input: &str,
    claude: Option<ClaudeSession>,
) -> Option<ConversationReport> {
    let agent = AgentId(words[1].into());
    let catalogue = built_in_catalogue();
    call(words).unwrap().report(ReportScene {
        rules: catalogue.hook_rules(&agent).unwrap(),
        catalogue: &catalogue,
        programs_above: &[
            above(4, &["sh", "-c", "report"]),
            above(3, &[words[1]]),
            above(2, &[words[1]]),
            above(1, &["zsh"]),
        ],
        input: &mut input.as_bytes(),
        claude,
    })
}

fn conversation_from(agent: &str, input: &str) -> Option<String> {
    report_from(&["report-conversation", agent], input)?.conversation
}

#[test]
fn only_the_report_word_makes_a_report() {
    assert!(call(&[]).is_none());
    assert!(call(&["--help", "codex"]).is_none());
    assert!(call(&["report-conversation"]).is_none());
    assert!(call(&["report-conversation", "codex"]).is_some());
}

#[test]
fn a_report_is_about_the_nearest_program_of_the_agent() {
    let input = r#"{"session_id":"one","transcript_path":"/a/file","prompt":"private"}"#;
    let report = report_from(&["report-conversation", "codex"], input);
    let expected = ConversationReport {
        agent: AgentId("codex".into()),
        conversation: Some("one".into()),
        folder: None,
        program: 3,
        program_started: STARTED,
    };
    assert_eq!(report, Some(expected));
}

#[test]
fn pi_can_report_a_folder_before_it_has_a_conversation() {
    let folder = std::env::temp_dir();
    let words = ["report-conversation", "pi", "", folder.to_str().unwrap()];
    let report = report_from(&words, "").unwrap();
    assert_eq!(report.conversation, None);
    assert_eq!(report.folder, Some(folder));
}

const CLAUDE_CALL: &[&str] = &["report-conversation", "claude"];
const CLAUDE_PROCESS: u32 = 3;
const CLAUDE_SESSION: &str = "foreground";

fn claude_session(program: u32, attended: &str) -> Option<ClaudeSession> {
    let variables = std::collections::BTreeMap::from([
        ("CLAUDE_PID", program.to_string()),
        ("CLAUDE_CODE_SESSION_ATTENDED", attended.to_owned()),
        ("CLAUDE_CODE_SESSION_ID", CLAUDE_SESSION.to_owned()),
    ]);
    ClaudeSession::from_environment(|name| variables.get(name).cloned())
}

fn claude_report(input: &serde_json::Value) -> Option<ConversationReport> {
    let session = claude_session(CLAUDE_PROCESS, "1");
    report_in_session(CLAUDE_CALL, &input.to_string(), session)
}

#[test]
fn claude_reports_only_the_destination_not_the_conversation_or_tool_input() {
    let main = std::env::temp_dir();
    let first = main.join("first");
    let second = main.join("second");
    let events = [
        json!({"hook_event_name":"SessionStart", "cwd":main}),
        json!({"hook_event_name":"CwdChanged", "new_cwd":first, "cwd":first}),
        json!({"hook_event_name":"PostToolUse", "tool_name":"EnterWorktree",
            "tool_response":{"worktreePath":second}, "cwd":second}),
        json!({"hook_event_name":"PostToolUse", "tool_name":"ExitWorktree",
            "tool_response":{"worktreePath":second, "restoredCwd":main}, "cwd":main}),
    ];
    for mut event in events {
        event["session_id"] = json!(CLAUDE_SESSION);
        event["tool_input"] = json!({"text":"private"});
        let report = claude_report(&event).unwrap();
        assert_eq!(report.program, CLAUDE_PROCESS);
        assert_eq!(report.program_started, STARTED);
        assert_eq!(report.conversation, None);
        assert_eq!(json!(report.folder), event["cwd"]);
    }
}

#[test]
fn claude_ignores_unattended_subagent_and_unconfirmed_switches() {
    let folder = std::env::temp_dir();
    let initial =
        json!({"session_id":CLAUDE_SESSION, "hook_event_name":"SessionStart", "cwd":folder});
    assert!(report_from(CLAUDE_CALL, &initial.to_string()).is_none());
    assert!(claude_session(CLAUDE_PROCESS, "0").is_none());
    let other = claude_session(CLAUDE_PROCESS + 1, "1");
    assert!(report_in_session(CLAUDE_CALL, &initial.to_string(), other).is_none());
    let changes = [
        json!({"session_id":"another"}),
        json!({"agent_id":"subagent"}),
        json!({"cwd":"relative"}),
        json!({"hook_event_name":"WorktreeCreate"}),
        json!({"hook_event_name":"CwdChanged", "new_cwd":folder.join("different")}),
        json!({"hook_event_name":"PostToolUse", "tool_name":"EnterWorktree",
            "tool_response":{"worktreePath":folder.join("different")}}),
        json!({"hook_event_name":"PostToolUse", "tool_name":"ExitWorktree",
            "tool_response":{"worktreePath":folder}}),
        json!({"hook_event_name":"PostToolUse", "tool_name":"Bash"}),
    ];
    for change in changes {
        let mut event = initial.clone();
        event
            .as_object_mut()
            .unwrap()
            .extend(change.as_object().unwrap().clone());
        assert!(claude_report(&event).is_none());
    }
}

#[test]
fn only_approved_report_formats_accept_absolute_folders() {
    let folder: PathBuf = std::env::temp_dir();
    let written = folder.to_str().unwrap();
    for words in [
        ["report-conversation", "pi", "session", "relative"],
        ["report-conversation", "codex", "session", written],
    ] {
        let report = report_from(&words, "").unwrap();
        assert_eq!(report.folder, None);
        assert_eq!(report.conversation.as_deref(), Some("session"));
    }
}

#[test]
fn each_agent_names_its_conversation_in_its_own_way() {
    let found = |agent, input| conversation_from(agent, input);
    assert_eq!(found("grok", r#"{"sessionId":"one"}"#), Some("one".into()));
    assert_eq!(
        found("agy", r#"{"conversationId":"two"}"#),
        Some("two".into())
    );
    assert_eq!(found("codex", r#"{"session_id":"one"}"#), None);
    let subagent = r#"{"sessionId":"one","subagentType":"explore"}"#;
    assert_eq!(found("grok", subagent), None);
}

struct RecordedInput {
    agent: &'static str,
    input: &'static str,
    conversation: Option<&'static str>,
}

const fn recorded(
    agent: &'static str,
    input: &'static str,
    conversation: Option<&'static str>,
) -> RecordedInput {
    RecordedInput {
        agent,
        input,
        conversation,
    }
}

const RECORDED_INPUTS: [RecordedInput; 13] = [
    recorded(
        "cline",
        r#"{"taskId":"a","sessionContext":{"rootSessionId":"b"}}"#,
        Some("b"),
    ),
    recorded("cline", r#"{"taskId":"a","parent_agent_id":"c"}"#, None),
    recorded(
        "cursor",
        r#"{"session_id":"a","hook_event_name":"sessionStart"}"#,
        Some("a"),
    ),
    recorded("devin", r#"{"hook_event_name":"Stop"}"#, None),
    recorded(
        "droid",
        r#"{"session_id":"a","prompt":"private"}"#,
        Some("a"),
    ),
    recorded(
        "gemini",
        r#"{"session_id":"a","prompt":"private"}"#,
        Some("a"),
    ),
    recorded("copilot", r#"{"sessionId":"a"}"#, Some("a")),
    recorded("kimi", r#"{"session_id":"session_a"}"#, Some("session_a")),
    recorded(
        "letta",
        r#"{"conversation_id":"conv-a","agent_id":"agent-b"}"#,
        Some("conv-a"),
    ),
    recorded(
        "letta",
        r#"{"conversation_id":"default","agent_id":"agent-b"}"#,
        Some("default:agent-b"),
    ),
    recorded("letta", r#"{"conversation_id":"default"}"#, None),
    recorded("muse", r#"{"session_id":"a"}"#, Some("a")),
    recorded("qwen", r#"{"session_id":"a"}"#, Some("a")),
];

#[test]
fn recorded_inputs_of_other_agents_are_understood() {
    for RecordedInput {
        agent,
        input,
        conversation,
    } in RECORDED_INPUTS
    {
        let found = conversation_from(agent, input);
        assert_eq!(found.as_deref(), conversation, "{agent}: {input}");
    }
}

#[test]
fn an_unknown_or_unusable_conversation_is_not_reported() {
    for input in [
        "",
        "nonsense",
        "{}",
        r#"{"sessionId":7}"#,
        r#"{"sessionId":"a; b"}"#,
    ] {
        assert_eq!(report_from(&["report-conversation", "grok"], input), None);
    }
}

#[test]
fn a_plugin_names_the_conversation_or_says_that_there_is_none_yet() {
    let named = report_from(&["report-conversation", "pi", "one"], "").unwrap();
    assert_eq!(named.conversation, Some("one".into()));
    let unused = report_from(&["report-conversation", "pi", ""], "").unwrap();
    assert_eq!(unused.conversation, None);
}

#[test]
fn nothing_is_reported_outside_of_the_agent() {
    let catalogue = built_in_catalogue();
    let report = call(&["report-conversation", "pi", "one"])
        .unwrap()
        .report(ReportScene {
            rules: catalogue.hook_rules(&AgentId("pi".into())).unwrap(),
            catalogue: &catalogue,
            programs_above: &[above(3, &["codex"])],
            input: &mut "".as_bytes(),
            claude: None,
        });
    assert_eq!(report, None);
}

#[test]
fn the_programs_above_this_one_are_found() {
    let found = programs_above(process::id());
    assert!(!found.is_empty());
    assert!(found.iter().all(|program| program.id != process::id()));
}

#[test]
fn an_agent_that_expects_json_always_gets_it() {
    let answer = |agent| call(&["report-conversation", agent]).unwrap().carry_out();
    assert_eq!(answer("agy"), "{}\n");
    assert_eq!(answer("codex"), "");
    assert_eq!(answer("no-such-agent"), "");
}
