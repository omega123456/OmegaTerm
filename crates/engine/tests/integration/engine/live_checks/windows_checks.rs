use std::fs;
use std::path::Path;

use omegaterm_engine::contract::agents::AgentStatus;

use super::checks::start;
use super::commands::Commands;

const POLICY_VARIABLE: &str = "PSExecutionPolicyPreference";
const PROFILE_FILE: &str = "Microsoft.PowerShell_profile.ps1";
const COMMAND_PROCESSOR: &str = r"C:\Windows\System32\cmd.exe";
const PRETEND_CLAUDE: &str = r#".\claude.exe /c "ping -n 4 127.0.0.1 >nul & exit 3""#;
const BLOCKED_ANSWER: &str = "the blocked profile ran";

pub struct ExpectedCompletion {
    pub typed: &'static str,
    pub offered: &'static str,
}

pub fn lists_completions(commands: &Commands, expected: &ExpectedCompletion) {
    let Some(tester) = start(commands) else {
        return;
    };
    tester.ask_text(expected.typed);
    tester.press_tab_until_completed(expected.offered);
}

pub fn completes_a_git_command(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    tester.ask_text("git check");
    tester.press_tab_until_completed("git checkout ");
}

pub fn claims_no_result(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    let finished = tester.run(commands.fail);
    assert_eq!(finished.known_exit_status(), None);
}

pub fn shows_that_an_agent_failed(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    fs::copy(COMMAND_PROCESSOR, tester.home.join("claude.exe")).unwrap();
    tester.run(PRETEND_CLAUDE);
    tester.wait_until("the agent has failed", |tester| {
        tester.agent_status() == Some(AgentStatus::Failed)
    });
}

pub fn works_with_the_restricted_policy(commands: &Commands) {
    unsafe { std::env::set_var(POLICY_VARIABLE, "Restricted") };
    let commands = Commands {
        prepare_home: write_profiles,
        ..*commands
    };
    let Some(tester) = start(&commands) else {
        return;
    };
    let first_output = tester.output();
    let policy = tester.run("Get-ExecutionPolicy");
    assert!(policy.exit_status.is_success());
    let output = tester.output();
    assert!(
        output.lines().any(|row| row.trim() == "Restricted"),
        "{output}"
    );
    tester.run("Write-Output still-works");
    assert!(tester.output().lines().any(|row| row == "still-works"));

    let has_profile = tester.run("if (-not (Test-Path $PROFILE)) { throw 'no profile' }");
    if !has_profile.exit_status.is_success() {
        println!("left out: there is no PowerShell profile that the policy could block");
        return;
    }
    let is_named = first_output.replace('\n', "").contains(PROFILE_FILE);
    assert!(is_named, "{first_output}");
    assert!(!first_output.contains(BLOCKED_ANSWER), "{first_output}");
}

fn write_profiles(home: &Path) {
    for folder in ["Documents/WindowsPowerShell", "Documents/PowerShell"] {
        let folder = home.join(folder);
        fs::create_dir_all(&folder).unwrap();
        let profile = format!("Write-Output '{BLOCKED_ANSWER}'");
        fs::write(folder.join(PROFILE_FILE), profile).unwrap();
    }
}
