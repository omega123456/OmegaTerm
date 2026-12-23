use std::fs;
use std::path::Path;
use std::time::Instant;

use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::shells::ShellId;

use super::checks::{start, start_with};
use super::commands::{ALIAS, Commands};
use crate::engine::pane_tester::{PaneTester, Plan};

const POLICY_VARIABLE: &str = "PSExecutionPolicyPreference";
const PROFILE_FILE: &str = "Microsoft.PowerShell_profile.ps1";
const COMMAND_PROCESSOR: &str = r"C:\Windows\System32\cmd.exe";
const PRETEND_CLAUDE: &str = r#".\claude.exe /c "ping -n 4 127.0.0.1 >nul & exit 3""#;
const COMMAND_OF_AN_UNLOADED_MODULE: &str = "Compress-Archive";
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

pub fn knows_programs_in_a_changed_path(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    let tools = tester.home.join("tools");
    fs::create_dir(&tools).unwrap();
    fs::write(tools.join("own-tool.cmd"), "@echo own tool\r\n").unwrap();
    tester.run(&command_adding_to_path(&(commands.shell)(), &tools));

    wait_until_known(&tester, "own-tool");
    tester.press_control('u');
    tester.ask_text("own-t");
    tester.press_tab_until_completed("own-tool");
}

pub fn knows_a_new_alias(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    tester.run(commands.make_alias);
    wait_until_known(&tester, ALIAS);
}

pub fn knows_commands_of_unloaded_modules(commands: &Commands) {
    let Some(tester) = start(commands) else {
        return;
    };
    let started = Instant::now();
    wait_until_known(&tester, COMMAND_OF_AN_UNLOADED_MODULE);
    println!(
        "remark: the commands of all modules were known after {:.1?}",
        started.elapsed()
    );
}

fn command_adding_to_path(shell: &ShellId, folder: &Path) -> String {
    let folder = folder.display();
    match shell {
        ShellId::Cmd => format!("set \"PATH=%PATH%;{folder}\""),
        _ => format!("$env:PATH += ';{folder}'"),
    }
}

fn wait_until_known(tester: &PaneTester, command: &str) {
    tester.ask_text(command);
    tester.wait_until(&format!("{command} is known"), |tester| {
        tester.has_command_line_colour(command, "fish_color_command")
    });
}

pub fn shows_that_an_agent_failed(commands: &Commands) {
    let plan = Plan {
        finds_agents: true,
        ..Plan::for_shell((commands.shell)())
    };
    let Some(tester) = start_with(plan) else {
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
