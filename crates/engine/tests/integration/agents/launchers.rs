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

const RANDOM_TEXT: &str = "Zq3vT8mXw2LrB7nKp5Hs";

fn assert_not_remembered(text: &str) {
    let found = launcher("claude", text, CommandSyntax::Posix);
    let is_forgotten = found == Launcher::NotRemembered;
    assert!(is_forgotten, "for {text}");
}

#[test]
fn names_that_stand_for_secrets_are_not_remembered() {
    for name in [
        "DB_PASS",
        "PASS",
        "MYSQL_PWD",
        "HTACCESS_PASSWD",
        "GPG_PASSPHRASE",
        "PROXY_AUTH",
        "SENTRY_DSN",
        "GITHUB_PAT",
        "SESSION_JWT",
        "LOGIN_COOKIE",
        "BEARER",
        "db_pass",
    ] {
        assert_not_remembered(&format!("{name}=abc claude"));
        assert_not_remembered(&format!("export {name}=abc; claude"));
        assert_not_remembered(&format!("set -gx {name} abc; claude"));
    }
    for option in ["--proxy-auth", "--db-pass", "--pat"] {
        assert_not_remembered(&format!("wrap run {option} abc -- claude"));
        assert_not_remembered(&format!("wrap run {option}=abc -- claude"));
    }
}

#[test]
fn names_that_only_contain_such_a_word_stay() {
    for text in [
        "GIT_AUTHOR_NAME=me claude",
        "PATH=/opt/tools:/usr/bin claude",
        "COMPASS=north claude",
        "export PATTERN=x ; claude",
        "export CODEX_HOME=/Users/pat/work ; claude",
        "set -gx CODEX_HOME /Users/pat/work ; claude",
    ] {
        assert_launcher("claude", text, text);
    }
}

#[test]
fn values_that_look_like_secrets_are_not_remembered() {
    for value in [
        "https://me:hunter2@example.com",
        "postgres://me:hunter2@one:5432,two:5432/data",
        "jdbc:postgresql://me:p/w@localhost/data",
        "sk-ant-abc",
        "ghp_abc",
        "github_pat_abc",
        "glpat-abc",
        "xoxb-abc",
        "AKIAABC",
        "eyJabc.eyJabc.abc",
        "https://ghp_abc@github.com/me/work",
        "https://hooks.example.com/services/Zq3vT8mXw2LrB7nKp5Hs",
        "https://example.com/?id=Zq3vT8mXw2LrB7nKp5Hs",
        "9f86d081884c7d659a2feaa0c55ad015",
        "Zq3vT8mXw2LrB7nKp5Hs/aB+cD9eF",
        RANDOM_TEXT,
    ] {
        for text in [
            format!("FOO='{value}' claude"),
            format!("export FOO='{value}' && claude"),
            format!("set -gx FOO '{value}'; claude"),
            format!("wrap run --value '{value}' -- claude"),
            format!("wrap run --value='{value}' -- claude"),
            format!("wrap run '{value}' -- claude"),
            format!("claude --add-dir '{value}'"),
            format!("claude --add-dir='{value}'"),
        ] {
            assert_not_remembered(&text);
        }
    }
    assert_not_remembered("wrap run --header 'Accept: Bearer ghp_abc' -- claude");
}

#[test]
fn secrets_are_found_in_every_syntax() {
    for (text, syntax) in [
        ("$env:FOO = 'ghp_abc'; claude", CommandSyntax::PowerShell),
        ("$env:MY_PASS='abc'; claude", CommandSyntax::PowerShell),
        ("set FOO=ghp_abc&& claude", CommandSyntax::Cmd),
        ("set \"MY_PASS=abc\" & claude", CommandSyntax::Cmd),
    ] {
        let is_forgotten = launcher("claude", text, syntax) == Launcher::NotRemembered;
        assert!(is_forgotten, "for {text}");
    }
}

#[test]
fn a_prompt_never_counts_as_a_secret() {
    for prompt in [
        RANDOM_TEXT,
        "why is ghp_abc refused",
        "open https://me:hunter2@example.com",
    ] {
        assert_launcher("claude", &format!("claude '{prompt}'"), "claude");
        assert_launcher(
            "claude",
            &format!("claude --verbose -- '{prompt}'"),
            "claude --verbose",
        );
    }
}

const ORDINARY_VALUES: [&str; 17] = [
    "value",
    "10",
    "gpt-5.2-codex",
    "claude-opus-4-5-20251101",
    "us.anthropic.claude-sonnet-4-5-20250929-v1:0",
    "openrouter/qwen/qwen3-coder-480b-a35b-instruct",
    "Qwen/Qwen2.5-Coder-32B-Instruct-GGUF",
    "accounts/fireworks/models/llama-v3p1-405b-instruct",
    "01998c3e-8f2a-7c41-9b5d-3e6f7a8b9c0d",
    "http://localhost:11434/v1",
    "https://registry.example.com/@scope/package",
    "~/work",
    "../other-project",
    "/Users/me/Projects/CustomerWebsite2026/packages/client",
    "/var/folders/3z/h1q2w3e4r5t6y7u8i9o0/T/work",
    "/nix/store/0c5b8vw40dy178xlpddw65q9gf1h2186-tools/bin",
    "danger-full-access",
];

#[test]
fn ordinary_values_stay() {
    for value in ORDINARY_VALUES {
        for text in [
            format!("FOO={value} claude"),
            format!("wrap run --value {value} -- claude"),
            format!("claude --model {value}"),
            format!("claude --model={value}"),
        ] {
            assert_launcher("claude", &text, &text);
        }
    }
    let windows_path = "claude --add-dir 'C:\\Users\\me\\CustomerWebsite2026'";
    let found = launcher("claude", windows_path, CommandSyntax::PowerShell);
    assert_eq!(found, Launcher::Command(windows_path.into()));
}

#[test]
fn every_kept_option_of_every_agent_stays_with_an_ordinary_value() {
    let catalogue = built_in_catalogue();
    for agent in catalogue.descriptions() {
        let Some(rules) = catalogue.resume_rules(&agent.id) else {
            continue;
        };
        let program = catalogue.program_to_resume(&agent.id).unwrap();
        let launcher_in = |text: &str| {
            let typed = TypedCommand {
                text,
                syntax: CommandSyntax::Posix,
            };
            catalogue.launcher_in(&agent.id, typed)
        };
        let options = rules
            .kept_options
            .iter()
            .flat_map(|option| ORDINARY_VALUES.map(|value| format!("{program} {option} {value}")));
        let flags = rules
            .kept_flags
            .iter()
            .map(|flag| format!("{program} {flag}"));
        for text in options.chain(flags) {
            let is_kept = launcher_in(&text) == Launcher::Command(text.clone());
            assert!(is_kept, "for {text}");
        }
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
