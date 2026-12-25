use omegaterm_engine::agents::command_words::CommandSyntax;
use omegaterm_engine::agents::launcher::{Launcher, TypedCommand};
use omegaterm_engine::contract::agents::AgentId;

use super::stage::built_in_catalogue;

fn launcher(agent: &str, text: &str, syntax: CommandSyntax) -> Launcher {
    built_in_catalogue().launcher_in(&AgentId(agent.into()), TypedCommand { text, syntax })
}

fn assert_launcher(agent: &str, text: &str, expected: &str) {
    let found = launcher(agent, text, CommandSyntax::Posix);
    assert_eq!(found, Launcher::Command(expected.into()), "for {text}");
}

fn assert_posix(text: &str, expected: &Launcher) {
    let found = launcher("claude", text, CommandSyntax::Posix);
    assert_eq!(found, *expected, "for {text}");
}

#[test]
fn the_prompt_is_left_out() {
    assert_launcher("claude", "claude", "claude");
    assert_launcher("claude", "claude 'fix the bug'", "claude");
    assert_launcher("claude", "claude fix the bug", "claude");
    assert_launcher("claude", "claude-personal \"fix it\"", "claude-personal");
    assert_launcher("claude", "claude -- --not an option", "claude");
    assert_launcher(
        "claude",
        "claude --system-prompt private --verbose",
        "claude --verbose",
    );
}

#[test]
fn a_program_is_known_by_its_path_or_package() {
    assert_launcher(
        "codex",
        "/opt/homebrew/bin/codex hello",
        "/opt/homebrew/bin/codex",
    );
    assert_launcher(
        "codex",
        "npx @openai/codex@latest hello",
        "npx @openai/codex@latest",
    );
    assert_launcher(
        "claude",
        "caffeinate -i claude hello",
        "caffeinate -i claude",
    );
}

#[test]
fn a_wrapper_ends_where_its_own_words_end() {
    assert_launcher(
        "claude",
        "cswap run me -- --model opus hello",
        "cswap run me -- --model opus",
    );
    assert_launcher("claude", "wrap run -- claude hello", "wrap run -- claude");
    assert_launcher("claude", "claude-personal -- hello", "claude-personal");
    assert_launcher("claude", "claude-personal ask claude", "claude-personal");
}

#[test]
fn only_listed_options_stay_and_earlier_conversations_are_left_out() {
    assert_launcher(
        "claude",
        "claude --resume 1234 --model=opus --effort high -c",
        "claude --model=opus --effort high",
    );
    assert_launcher("claude", "FOO=1 claude -c", "FOO=1 claude");
    assert_launcher("codex", "codex -m o3 resume 1234", "codex -m o3");
    assert_launcher("claude", "claude --model", "claude");
    assert_launcher(
        "claude",
        "claude --add-dir '../my work'",
        "claude --add-dir '../my work'",
    );
}

#[test]
fn steps_that_prepare_the_shell_stay() {
    assert_launcher("codex", "cd x && codex", "cd x && codex");
    assert_launcher(
        "codex",
        "source .env; make; codex hi",
        "source .env ; codex",
    );
    assert_launcher(
        "codex",
        "export CODEX_HOME=~/work; codex",
        "export CODEX_HOME=~/work ; codex",
    );
}

#[test]
fn a_text_that_is_too_complex_is_unclear() {
    for text in [
        "cat notes | claude",
        "claude \"$(cat notes)\"",
        "claude \"`cat notes`\"",
        "claude 'never closed",
        "claude one\nclaude two",
        "(claude)",
        "claude > file",
        "make agent",
        "bash",
        "",
        "FOO=1",
    ] {
        assert_posix(text, &Launcher::Unclear);
    }
}

#[test]
fn private_commands_and_secrets_are_not_remembered() {
    for text in [
        " claude",
        "ANTHROPIC_API_KEY=abc claude",
        "export GITHUB_TOKEN=abc && claude",
        "set -x MY_SECRET abc; claude",
        "claude --api-key abc",
        "ANTHROPIC_API_KEY=abc claude \"$(cat notes)\"",
    ] {
        assert_posix(text, &Launcher::NotRemembered);
    }
}

#[test]
fn a_command_for_one_answer_is_not_remembered() {
    for text in [
        "claude -p hello",
        "claude mcp list",
        "claude -p \"$(cat notes)\"",
    ] {
        assert_posix(text, &Launcher::NotRemembered);
    }
    assert_launcher("claude", "claude check the mcp", "claude");
}

#[test]
fn quoting_of_powershell_is_understood() {
    let found = |text| launcher("claude", text, CommandSyntax::PowerShell);
    let command = |text: &str| Launcher::Command(text.into());

    assert_eq!(found("claude 'it''s broken'"), command("claude"));
    assert_eq!(found("claude \"say `\"hi`\"\""), command("claude"));
    assert_eq!(
        found("claude --add-dir 'C:\\My Work' hello"),
        command("claude --add-dir 'C:\\My Work'")
    );
    assert_eq!(
        found("$env:CLAUDE_CONFIG_DIR='C:\\two'; claude"),
        command("$env:CLAUDE_CONFIG_DIR='C:\\two' ; claude")
    );
    assert_eq!(found("$env:API_KEY = 'x'; claude"), Launcher::NotRemembered);
    assert_eq!(found("& claude"), Launcher::Unclear);
    assert_eq!(found("claude \"$(cat x)\""), Launcher::Unclear);
}

#[test]
fn quoting_of_cmd_is_understood() {
    let found = |text| launcher("claude", text, CommandSyntax::Cmd);
    let command = |text: &str| Launcher::Command(text.into());

    assert_eq!(found("claude \"it's broken\""), command("claude"));
    assert_eq!(found("cd work & claude hi"), command("cd work & claude"));
    assert_eq!(
        found("claude.cmd --model opus a^&b"),
        command("claude.cmd --model opus")
    );
    assert_eq!(found("type notes | claude"), Launcher::Unclear);
}
