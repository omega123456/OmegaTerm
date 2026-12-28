use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use omegaterm_engine::folders::BundledFolders;
use omegaterm_engine::shells::power_shell::hooks_of_power_shell;
use tempfile::TempDir;

const CASES: &str = include_str!("ssh_cases.txt");
const DECISIONS_OF_POWER_SHELL: &str = r#"
$ErrorActionPreference = 'Stop'
. ([scriptblock]::Create([System.IO.File]::ReadAllText((Join-Path $scripts 'ssh.ps1'))))
function Get-SshProgram { 'a program' }
function Get-SshReport {
    if ($report -match 'fails') { return }
    'user someone', 'hostname web1', 'port 22', 'requesttty auto'
    if ($report -notmatch 'sessiontype-unknown') { 'sessiontype default', 'stdinnull no', 'forkafterauthentication no' }
    $report -split ','
}
function Send-Message([string]$content) { $script:told = $content }
function Show-Decision {
    $words = Join-SshArguments $args
    $login = Find-SshLogin $words
    if (-not $login) { return 'runs untouched' }
    $login.number = 'number'
    Send-SshStart $login
    $letters = ($script:told -split ';')[-1]
    if (-not $letters) { return "follows $($login.name)" }
    "follows $($login.name) with $letters"
}
function Test-HasFunction([string]$line) {
    Update-SshFunction $line
    Test-Path -Path Function:ssh
}
foreach ($line in Get-Content -LiteralPath $cases) {
    $arguments, $report, $null = $line -split '\|(?=[^|]*\|[^|]*$)|\|(?=[^|]*$)'
    if (-not (Test-HasFunction "ssh $arguments")) { 'runs untouched'; continue }
    Invoke-Expression "Show-Decision $arguments"
}
"#;
const LINES_OF_POWER_SHELL: &str = r#"
$ErrorActionPreference = 'Stop'
. ([scriptblock]::Create([System.IO.File]::ReadAllText((Join-Path $scripts 'ssh.ps1'))))
function Get-SshProgram { 'a program' }
Set-Alias -Name s -Value ssh
foreach ($line in Get-Content -LiteralPath $cases) {
    Update-SshFunction $line
    $isThere = Test-Path -Path Function:ssh
    "$isThere $script:endsWithSsh"
}
"#;

struct Case {
    line: &'static str,
    expected: &'static str,
}

fn cases() -> Vec<Case> {
    CASES
        .lines()
        .map(|line| Case {
            line,
            expected: line.rsplit('|').next().unwrap().trim(),
        })
        .collect()
}

fn scripts() -> PathBuf {
    BundledFolders::of_current_program()
        .unwrap()
        .shell_scripts()
}

pub fn answers_of(output: &Output) -> Vec<String> {
    let mistakes = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success() && mistakes.is_empty(), "{mistakes}");
    let answers = String::from_utf8_lossy(&output.stdout);
    answers.lines().map(|line| line.trim().into()).collect()
}

fn expect_every_decision(decisions: &[String]) {
    let cases = cases();
    assert_eq!(decisions.len(), cases.len(), "{decisions:?}");
    for (case, decision) in cases.iter().zip(decisions) {
        assert_eq!(decision, case.expected, "{}", case.line);
    }
}

#[cfg(unix)]
mod in_posix_shells {
    use super::*;
    use crate::engine::remote_shells::newer_bash;
    use crate::scripts_to_run::write_program;

    const SSH: &str = r#"#!/bin/sh
case $2 in 'cat '*) eval "$2"; exit ;; esac
{ for argument; do printf '<%s>' "$argument"; done; echo; } >>"$SSH_LOG"
[ "$1" = -G ] || exit 0
case $SSH_REPORT in *fails*) exit 255 ;; esac
printf '%s\n' 'user someone' 'hostname web1' 'port 22' 'requesttty auto'
case $SSH_REPORT in
    *sessiontype-unknown*) ;;
    *) printf '%s\n' 'sessiontype default' 'stdinnull no' 'forkafterauthentication no' ;;
esac
printf '%s\n' "$SSH_REPORT" | tr ',' '\n' | sed 's/^ *//; s/ *$//'
"#;
    const DECISIONS: &str = r#"
omegaterm_folder=$1
export SSH_LOG=$1/log SSH_REPORT=
omegaterm_encode() { REPLY=$1; }
omegaterm_tell() { [ "${1%%;*}" != connecting ] || told=$1; }
. "$2/following.sh"
. "$2/ssh.sh"
omegaterm_is_at_a_terminal() { :; }
show() { for argument; do printf '<%s>' "$argument"; done; }
while IFS= read -r line; do
    without_expected=${line%|*}
    SSH_REPORT=${without_expected##*|}
    arguments=${without_expected%|*}
    told=
    eval "ssh $arguments" >/dev/null
    given=$(eval "show $arguments")
    ran=$(tail -n 1 "$SSH_LOG")
    name=${told#connecting;*;}
    letters=${told##*;}
    case $ran in
        "$given") echo 'runs untouched' ;;
        "<-t>$given<exec sh -c '"*"'>") echo "follows ${name%%;*}${letters:+ with $letters}" ;;
        *) echo "ran $ran" ;;
    esac
done <"$1/cases"
"#;

    const DESCRIPTORS_OF_THE_PERSON: &str = r#"
omegaterm_folder=$1
. "$2/following.sh"
. "$2/ssh.sh"
echo 'the text of the file' >"$1/text"
ssh web1 'cat <&3' 3<"$1/text"
ssh web1 'cat <&9' 9<"$1/text"
"#;

    const LOGIN_AND_COMMAND: &str = r#"
omegaterm_folder=$1
SSH_LOG=$1/log
export SSH_LOG
omegaterm_encode() { REPLY=$1; }
omegaterm_tell() { :; }
. "$2/following.sh"
. "$2/ssh.sh"
omegaterm_is_at_a_terminal() { :; }
ssh web1
tail -n 1 "$SSH_LOG" | cut -c 1-23
ssh web1 uptime
tail -n 1 "$SSH_LOG"
"#;

    fn decisions_of(shell: &Path) -> Vec<String> {
        answers_in(shell, DECISIONS)
    }

    fn answers_in(shell: &Path, script: &str) -> Vec<String> {
        let folder = TempDir::new().unwrap();
        let file = |name: &str| folder.path().join(name);
        write_program(&file("ssh"), SSH);
        fs::write(file("cases"), CASES).unwrap();
        fs::write(file("ssh-start"), "exec sh -c 'ESCAPE NUMBER BELL'\n").unwrap();
        fs::write(file("script"), script).unwrap();
        let output = Command::new(shell)
            .arg(file("script"))
            .arg(folder.path())
            .arg(scripts())
            .env("PATH", format!("{}:/usr/bin:/bin", folder.path().display()))
            .output();
        answers_of(&output.unwrap())
    }

    #[test]
    fn bash_touches_only_logins() {
        expect_every_decision(&decisions_of(Path::new("/bin/bash")));
    }

    #[test]
    fn zsh_touches_only_logins() {
        expect_every_decision(&decisions_of(Path::new("/bin/zsh")));
    }

    fn login_and_command_with(shell: &str, options: &str) -> Vec<String> {
        let script = format!("{options}\n{LOGIN_AND_COMMAND}");
        answers_in(Path::new(shell), &script)
    }

    fn expect_the_same_logins_with(options: &str) {
        let answers = login_and_command_with("/bin/zsh", options);
        let expected = ["<-t><web1><exec sh -c '", "<web1><uptime>"];
        assert_eq!(answers, expected);
    }

    #[test]
    fn zsh_follows_the_same_logins_with_builtins_of_posix() {
        expect_the_same_logins_with("setopt posix_builtins");
    }

    #[test]
    fn zsh_follows_the_same_logins_as_sh() {
        expect_the_same_logins_with("emulate sh");
    }

    #[test]
    fn zsh_follows_the_same_logins_as_ksh() {
        expect_the_same_logins_with("emulate ksh");
    }

    #[test]
    fn zsh_follows_the_same_logins_with_quotes_of_csh() {
        expect_the_same_logins_with("setopt csh_junkie_quotes");
    }

    fn expect_plain_logins_with_assignments_anywhere(shell: &str) {
        let answers = login_and_command_with(shell, "set -k");
        assert_eq!(answers, ["<web1>", "<web1><uptime>"]);
    }

    #[test]
    fn bash_touches_no_login_while_it_takes_assignments_anywhere() {
        expect_plain_logins_with_assignments_anywhere("/bin/bash");
    }

    #[test]
    fn a_newer_bash_touches_no_login_while_it_takes_assignments_anywhere() {
        if let Some(bash) = newer_bash() {
            expect_plain_logins_with_assignments_anywhere(&bash);
        }
    }

    #[test]
    fn a_newer_bash_touches_only_logins() {
        if let Some(bash) = newer_bash() {
            expect_every_decision(&decisions_of(Path::new(&bash)));
        }
    }

    fn expect_every_file_descriptor_of_the_person(shell: &Path) {
        let answers = answers_in(shell, DESCRIPTORS_OF_THE_PERSON);
        let expected = ["the text of the file", "the text of the file"];
        assert_eq!(answers, expected);
    }

    #[test]
    fn every_file_descriptor_of_the_person_reaches_ssh_from_bash() {
        expect_every_file_descriptor_of_the_person(Path::new("/bin/bash"));
    }

    #[test]
    fn every_file_descriptor_of_the_person_reaches_ssh_from_zsh() {
        expect_every_file_descriptor_of_the_person(Path::new("/bin/zsh"));
    }

    #[test]
    fn every_file_descriptor_of_the_person_reaches_ssh_from_a_newer_bash() {
        if let Some(bash) = newer_bash() {
            expect_every_file_descriptor_of_the_person(Path::new(&bash));
        }
    }
}

fn program_in_path(name: &str) -> Option<PathBuf> {
    let folders = env::var_os("PATH")?;
    env::split_paths(&folders)
        .map(|folder| folder.join(name))
        .find(|program| program.is_file())
}

fn power_shell() -> Option<PathBuf> {
    if cfg!(windows) {
        return Some("powershell.exe".into());
    }
    program_in_path("pwsh")
}

fn quoted(path: &Path) -> String {
    format!("'{}'", path.display())
}

fn answers_of_power_shell(program: &Path, script: &str, lines: &str) -> Vec<String> {
    let folder = TempDir::new().unwrap();
    let cases = folder.path().join("cases");
    fs::write(&cases, lines).unwrap();
    let places = format!(
        "$cases = {}\n$scripts = {}\n",
        quoted(&cases),
        quoted(&scripts())
    );
    let output = Command::new(program)
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"])
        .arg(places + script)
        .env("HOME", folder.path())
        .output();
    answers_of(&output.unwrap())
}

#[test]
fn power_shell_touches_only_logins() {
    if let Some(program) = power_shell() {
        let decisions = answers_of_power_shell(&program, DECISIONS_OF_POWER_SHELL, CASES);
        expect_every_decision(&decisions);
    }
}

const TYPED_LINES: [(&str, &str); 18] = [
    ("ssh web1", "True True"),
    ("s web1", "True True"),
    ("ssh -p 2222 $server", "True True"),
    ("cd shop; ssh web1", "True True"),
    ("ssh web1; Get-Date", "True False"),
    ("if ($true) { ssh web1 }", "True False"),
    ("Get-Date", "False False"),
    ("ssh web1 uptime", "False False"),
    ("ssh web1 'ls -- a' 1.50", "False False"),
    ("ssh web1 | Select-Object -First 1", "False False"),
    ("Get-Content keys | ssh web1", "False False"),
    ("ssh web1 > output.txt", "False False"),
    ("$answer = ssh web1", "False False"),
    ("\"$(ssh web1)\"", "False False"),
    ("(ssh web1).Length", "False False"),
    ("function work { ssh web1 }", "False False"),
    ("ssh web1; ssh web2 cat file > copy", "False False"),
    ("ssh.exe web1", "False False"),
];

#[test]
fn power_shell_has_the_function_only_while_a_line_opens_a_login() {
    let Some(program) = power_shell() else {
        return;
    };
    let lines = TYPED_LINES.map(|(line, _)| line).join("\n");
    let answers = answers_of_power_shell(&program, LINES_OF_POWER_SHELL, &lines);
    assert_eq!(answers.len(), TYPED_LINES.len(), "{answers:?}");
    for ((line, expected), answer) in TYPED_LINES.iter().zip(&answers) {
        assert_eq!(answer, expected, "{line}");
    }
}

#[test]
fn the_hooks_of_power_shell_contain_the_functions_for_ssh() {
    let hooks = hooks_of_power_shell(&scripts()).unwrap();
    assert!(hooks.contains("function Update-SshFunction"));
    assert!(!hooks.contains("FUNCTIONS_FOR_SSH"));
    assert!(hooks_of_power_shell(Path::new("/missing")).is_err());
}
