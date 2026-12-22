use std::fs;
use std::path::Path;

use omegaterm_engine::contract::requests::{PaneRequest, ScrollMove};
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::folders::PersonalFolders;
use omegaterm_engine::logging;

use super::pane_tester::{PaneTester, Plan};

const PLANTED_VALUE: &str = "planted-secret-value-90210";

fn plant_value(home: &Path) {
    let text = format!("export PLANTED={PLANTED_VALUE}\n");
    for file in [".zshrc", ".bash_profile"] {
        fs::write(home.join(file), &text).unwrap();
    }
}

fn start_planted_pane(shell: ShellId) -> PaneTester {
    let tester = PaneTester::start(Plan {
        prepare_home: plant_value,
        ..Plan::for_shell(shell)
    });
    tester.wait_for_command_line();
    tester
}

fn secret_in(script: &str) -> String {
    let start = script.find("9278;").unwrap() + "9278;".len();
    script[start..].split(';').next().unwrap().into()
}

fn secret_of_zsh(tester: &PaneTester) -> String {
    tester.run("print -rn -- $PROMPT > prompt.txt");
    secret_in(&fs::read_to_string(tester.home.join("prompt.txt")).unwrap())
}

fn secret_of_bash(tester: &PaneTester) -> String {
    tester.pane_file("secret").trim_end().into()
}

fn check_that_nothing_private_is_shown(shell: ShellId, secret_of: fn(&PaneTester) -> String) {
    let tester = start_planted_pane(shell);
    let folders = PersonalFolders::in_home(&tester.home);
    folders.create().unwrap();
    let running_log = logging::start(&folders).unwrap();

    let secret = secret_of(&tester);
    assert_eq!(secret.len(), 32);
    tester.run("env; set | grep -v PLANTED; seq 200");
    tester.run("env | grep -c OMEGATERM");
    tester.run("declare -p | grep -v PLANTED; trap; alias; set | grep -c PLANTED");

    log::logger().flush();
    drop(running_log);
    let log_text = text_of_files_in(&folders.logs());
    let whole_text = whole_output(&tester);
    assert!(whole_text.contains("199\n200\n"));
    assert!(!whole_text.contains(&secret));
    assert!(!log_text.contains(&secret));
    assert!(!log_text.contains(PLANTED_VALUE));
    assert_eq!(whole_text.matches(PLANTED_VALUE).count(), 1);
}

#[test]
fn zsh_shows_and_logs_no_secret_or_variable_value() {
    check_that_nothing_private_is_shown(ShellId::Zsh, secret_of_zsh);
}

#[test]
fn bash_shows_and_logs_no_secret_or_variable_value() {
    check_that_nothing_private_is_shown(ShellId::Bash, secret_of_bash);
}

#[test]
fn tracing_commands_shows_no_secret_or_variable_value() {
    for shell in [ShellId::Zsh, ShellId::Bash] {
        let tester = start_planted_pane(shell);
        tester.run("set -x");
        tester.run("export CHANGED=1");
        tester.run("echo traced");
        let shown = whole_output(&tester);
        assert!(shown.contains("echo traced\ntraced\n"), "{shown}");
        for hidden in [PLANTED_VALUE, "9278"] {
            assert!(!shown.contains(hidden), "{shown}");
        }
    }
}

#[test]
fn passing_a_value_to_the_command_line_does_not_show_it() {
    for shell in [ShellId::Zsh, ShellId::Bash] {
        let tester = start_planted_pane(shell);
        tester.run("echo done");
        let shown = whole_output(&tester) + &tester.command_line();
        assert!(!shown.contains(PLANTED_VALUE));
    }
}

#[test]
fn only_the_person_can_read_the_message_files() {
    use std::os::unix::fs::PermissionsExt;

    const EVERYONE_ELSE: u32 = 0o077;
    let tester = start_planted_pane(ShellId::Bash);
    let folder = PersonalFolders::in_home(&tester.home).pane_messages(tester.pane);
    for file in [
        "names",
        "names.fish",
        "message",
        "command",
        "colours.fish",
        "secret",
        ".",
    ] {
        let mode = fs::metadata(folder.join(file))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & EVERYONE_ELSE, 0, "{file}");
    }
}

fn text_of_files_in(folder: &Path) -> String {
    fs::read_dir(folder)
        .unwrap()
        .map(|file| fs::read_to_string(file.unwrap().path()).unwrap())
        .collect()
}

fn whole_output(tester: &PaneTester) -> String {
    tester.ask(PaneRequest::Scroll(ScrollMove::ToTop));
    tester.wait_until_quiet();
    let mut text = tester.output();
    let page = usize::from(tester.snapshot().size.rows);
    while tester.snapshot().scroll.lines_below > 0 {
        tester.ask(PaneRequest::Scroll(ScrollMove::LinesDown(page)));
        tester.wait_until_quiet();
        text.push_str(&tester.output());
    }
    text
}
