use std::fs;
use std::path::Path;

use super::checks::start;
use super::commands::Commands;

const POLICY_VARIABLE: &str = "PSExecutionPolicyPreference";
const PROFILE_FILE: &str = "Microsoft.PowerShell_profile.ps1";
const BLOCKED_PROFILE: &str = "Write-Output 'the blocked profile ran'";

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

pub fn works_with_the_restricted_policy(commands: &Commands) {
    unsafe { std::env::set_var(POLICY_VARIABLE, "Restricted") };
    let Some(tester) = start(commands) else {
        return;
    };
    tester.run("Set-Content -LiteralPath profile-path.txt -Value $PROFILE -Encoding utf8");
    let profile = fs::read_to_string(tester.home.join("profile-path.txt")).unwrap();
    let profile = Path::new(profile.trim_start_matches('\u{feff}').trim());
    let is_inside_test_home = profile.starts_with(&tester.home);
    if !is_inside_test_home && !profile.exists() {
        println!(
            "left out: no profile exists that the policy could block, at {}",
            profile.display()
        );
    }
    if is_inside_test_home {
        fs::create_dir_all(profile.parent().unwrap()).unwrap();
        fs::write(profile, BLOCKED_PROFILE).unwrap();
    }
    let has_profile = profile.exists();
    drop(tester);

    let tester = start(commands).unwrap();
    let first_output = tester.output().replace('\n', "");
    assert!(first_output.contains(PROFILE_FILE) || !has_profile);
    let policy = tester.run("Get-ExecutionPolicy");
    assert!(policy.exit_status.is_success());
    assert!(
        tester.output().contains("Restricted"),
        "{}",
        tester.output()
    );
    assert!(!tester.output().contains("the blocked profile ran"));
    tester.run("Write-Output still-works");
    assert!(tester.output().lines().any(|row| row == "still-works"));
}
