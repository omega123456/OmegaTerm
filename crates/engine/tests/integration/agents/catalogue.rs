use std::fs;

use omegaterm_engine::agents::catalogue::{Catalogue, CatalogueError};
use omegaterm_engine::agents::programs::RunningProgram;
use omegaterm_engine::contract::agents::AgentId;
use tempfile::TempDir;

use super::stage::{built_in_catalogue, program};

const AGENTS: [&str; 22] = [
    "Amp Am",
    "Antigravity An",
    "Claude Code Cl",
    "Cline Ci",
    "Codex Cx",
    "Cursor Cu",
    "Devin De",
    "Droid Dr",
    "Gemini CLI Ge",
    "GitHub Copilot Co",
    "Grok Gr",
    "Hermes He",
    "Kilo Ki",
    "Kimi Km",
    "Kiro Kr",
    "Letta Le",
    "Maki Ma",
    "Muse Mu",
    "OpenCode Op",
    "Pi Pi",
    "Qoder Qo",
    "Qwen Qw",
];

fn agent_of(program: &RunningProgram) -> Option<String> {
    built_in_catalogue()
        .agent_running_as(program)
        .map(|agent| agent.id.0.clone())
}

#[track_caller]
fn assert_agent(command_line: &[&str], expected: Option<&str>) {
    let agent = agent_of(&program(command_line));
    assert_eq!(agent.as_deref(), expected, "{command_line:?}");
}

#[test]
fn every_agent_has_a_name_and_a_mark() {
    let catalogue = built_in_catalogue();
    let agents: Vec<String> = catalogue
        .descriptions()
        .map(|agent| format!("{} {}", agent.name, agent.mark))
        .collect();

    assert_eq!(agents, AGENTS);
    assert!(catalogue.contains(&AgentId("claude".into())));
    assert!(!catalogue.contains(&AgentId("vim".into())));
}

#[test]
fn only_claude_code_pastes_images_with_alt_v_on_windows() {
    let catalogue = built_in_catalogue();
    let agents: Vec<&str> = catalogue
        .descriptions()
        .filter(|agent| agent.pastes_images_with_alt_v_on_windows)
        .map(|agent| agent.name.as_str())
        .collect();

    assert_eq!(agents, ["Claude Code"]);
}

#[test]
fn an_agent_is_found_by_its_program() {
    assert_agent(&["claude"], Some("claude"));
    assert_agent(
        &["/Users/someone/.local/bin/Claude", "--resume"],
        Some("claude"),
    );
    assert_agent(&[r"C:\Tools\opencode.exe"], Some("opencode"));
    assert_agent(&["cursor-agent.cmd"], Some("cursor"));
    assert_agent(&["Kimi Code"], Some("kimi"));
    assert_agent(&["muse-bin-0.1.0-R708.1"], Some("muse"));
}

#[test]
fn a_program_is_also_found_by_the_name_of_its_file() {
    let renamed = RunningProgram {
        name: "codex".into(),
        arguments: vec!["a changed title".into()],
        ..RunningProgram::default()
    };
    let without_arguments = RunningProgram {
        name: "codex.exe".into(),
        ..RunningProgram::default()
    };

    assert_eq!(agent_of(&renamed).as_deref(), Some("codex"));
    assert_eq!(agent_of(&without_arguments).as_deref(), Some("codex"));
}

#[test]
fn an_agent_is_found_by_the_script_that_node_or_bun_runs() {
    assert_agent(&["node", "/opt/homebrew/bin/gemini"], Some("gemini"));
    assert_agent(&["bun", "--smol", "/home/someone/bin/pi.js"], Some("pi"));
    assert_agent(&["node", "--require", "hook.js", "codex.js"], Some("codex"));
    assert_agent(&["node", "--", "/usr/local/bin/qwen"], Some("qwen"));
}

#[test]
fn an_agent_is_found_by_the_package_of_its_script() {
    let packages = [
        (
            r"C:\npm\node_modules\@google\gemini-cli\bundle\index.js",
            "gemini",
        ),
        (
            "/lib/node_modules/@qwen-code/qwen-code/cli-entry.js",
            "qwen",
        ),
        ("/lib/node_modules/@github/copilot/npm-loader.js", "copilot"),
        (
            "/lib/node_modules/@moonshot-ai/kimi-code/dist/main.mjs",
            "kimi",
        ),
        (
            "/lib/node_modules/@earendil-works/pi-coding-agent/dist/bundle/cli.js",
            "pi",
        ),
        (
            r"C:\Local\cursor-agent\versions\2026.08.11-e8\index.js",
            "cursor",
        ),
    ];
    for (script, agent) in packages {
        assert_agent(&["node.exe", "--no-warnings", script], Some(agent));
    }
}

#[test]
fn an_agent_is_found_when_python_runs_it() {
    assert_agent(&["python3.12", "/venv/bin/hermes"], Some("hermes"));
    assert_agent(&["python", "-m", "hermes_cli.main"], Some("hermes"));
    assert_agent(
        &["pythonw.exe", "-X", "utf8", "-m", "hermes_cli"],
        Some("hermes"),
    );
    assert_agent(
        &[
            "python3",
            "/venv/lib/python3.12/site-packages/hermes_cli/main.py",
        ],
        Some("hermes"),
    );
    assert_agent(
        &[
            "python3",
            "-I",
            "-c",
            "import sys\nfrom hermes_cli.main import main\nmain()",
        ],
        Some("hermes"),
    );
    assert_agent(&["python3", "--", "/venv/bin/hermes"], Some("hermes"));
}

#[test]
fn other_programs_are_not_agents() {
    let other_programs: [&[&str]; 14] = [
        &["vim", "claude"],
        &["zsh"],
        &["muse-bin-next"],
        &["claude-helper"],
        &["node"],
        &["node", "--"],
        &["node", "server.js", "claude"],
        &["node", "-e", "claude"],
        &["node", "/code/my-app/node_modules/other/index.js"],
        &["node", "/code/gemini-cli/index.js"],
        &["python3", "-m", "http.server"],
        &["python3", "-c", "print('hermes_cli')"],
        &["pythonic", "/venv/bin/hermes"],
        &["python3", "-m"],
    ];
    for command_line in other_programs {
        assert_agent(command_line, None);
    }
}

#[test]
fn a_missing_or_broken_catalogue_is_reported() {
    let folder = TempDir::new().unwrap();
    let missing = Catalogue::load(folder.path()).unwrap_err();
    assert!(matches!(missing, CatalogueError::NotOpened(_)));

    fs::write(
        folder.path().join("catalogue.toml"),
        "[[agents]]\nid = 'one'",
    )
    .unwrap();
    let broken = Catalogue::load(folder.path()).unwrap_err();
    assert!(matches!(broken, CatalogueError::Unreadable(_)));
}
