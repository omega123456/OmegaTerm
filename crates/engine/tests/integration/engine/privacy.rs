use std::fs;
use std::path::Path;
use std::sync::Arc;

use omegaterm_engine::contract::input::NamedKey;
use omegaterm_engine::contract::requests::{PaneRequest, ScrollMove};
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::folders::PersonalFolders;
use omegaterm_engine::logging;

use super::pane_tester::{PaneTester, Plan};
use super::ssh_stand_in::{self, Server, wait_for_server};
use super::stand_in::{self, RecordedOutput, StandIn};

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

const RECORDS_WHAT_IS_TYPED: &str = r#"#!/usr/bin/python3
import os, pty, sys
linux = os.path.join(os.path.dirname(sys.argv[0]), "linux")
os.chdir(linux)
shell = open("shell").read()
os.environ.update(HOME=linux, SHELL=shell, TMPDIR=os.path.join(linux, "tmp"))
for start in ("start", "typed"):
    open(start, "wb").close()
def note(name, data):
    with open(name, "ab") as record:
        record.write(data)
    return data
note("start", " ".join(sys.argv).encode())
pty.spawn(["sh", "-c", sys.argv[-1]], stdin_read=lambda typed: note("typed", os.read(typed, 1024)))
"#;

fn prepare_linux(home: &Path) {
    let linux = home.join("linux");
    for folder in ["tmp", "folder-name-90210"] {
        fs::create_dir_all(linux.join(folder)).unwrap();
    }
    fs::write(linux.join("folder-name-90210/file-name-90210"), "").unwrap();
    plant_value(&linux);
}

fn check_what_travels_to_and_from_linux(prepare_home: fn(&Path)) {
    let record = RecordedOutput::default();
    let mut settings = Settings::default();
    settings.general.shell_prompt = true;
    let tester = stand_in::start(StandIn {
        record: Arc::clone(&record),
        settings,
        prepare_home,
        start_folder: Some(r"C:\Users\me".into()),
        ..StandIn::of(ShellId::Wsl("Ubuntu".into()), RECORDS_WHAT_IS_TYPED)
    });
    let folders = PersonalFolders::in_home(&tester.home);
    folders.create().unwrap();
    let running_log = logging::start(&folders).unwrap();
    tester.run("cd folder-name-90210");
    tester.ask_text("cat file-na");
    tester.wait_for_typed("cat file-na");
    tester.press_named(NamedKey::Tab);
    tester.wait_for_typed("cat file-name-90210");
    tester.press_named(NamedKey::Enter);
    tester.wait_for_output("cat file-name-90210");
    tester.run("(exit 3)");
    log::logger().flush();
    drop(running_log);

    let stream = String::from_utf8_lossy(&record.lock().unwrap()).into_owned();
    let read = |name: &str| fs::read_to_string(tester.home.join("linux").join(name)).unwrap();
    let start = read("start");
    let typed = read("typed");
    let secret = stream.split(";there;").nth(1).unwrap();
    let secret = secret.split(';').next().unwrap();
    assert_eq!(secret.len(), 32);
    assert!(!stream.contains(PLANTED_VALUE));
    assert!(typed.contains("omegaterm-begin"));
    assert!(!typed.contains(secret) && !start.contains(secret));
    assert!(!start.contains("hooks") && !start.contains("PROMPT"));
    let log_text = text_of_files_in(&folders.logs());
    for private in ["90210", secret, "exit 3"] {
        assert!(!log_text.contains(private), "{private} in {log_text}");
    }
}

fn prepare_linux_with_bash(home: &Path) {
    prepare_linux(home);
    fs::write(home.join("linux/shell"), "/bin/bash").unwrap();
}

fn prepare_linux_with_zsh(home: &Path) {
    prepare_linux(home);
    fs::write(home.join("linux/shell"), "/bin/zsh").unwrap();
}

#[test]
fn bash_elsewhere_sends_no_value_and_is_told_no_secret() {
    check_what_travels_to_and_from_linux(prepare_linux_with_bash);
}

#[test]
fn zsh_elsewhere_sends_no_value_and_is_told_no_secret() {
    check_what_travels_to_and_from_linux(prepare_linux_with_zsh);
}

const PRIVATE_SERVER: &str = "server-90210";

fn prepare_private_server(home: &Path, login_shell: &str) {
    ssh_stand_in::install(home);
    ssh_stand_in::add_server(home, &Server::with_shell(PRIVATE_SERVER, login_shell));
    ssh_stand_in::name_the_account(home, PRIVATE_SERVER, "user-90210");
    let on_server = ssh_stand_in::server_home(home, PRIVATE_SERVER);
    fs::write(on_server.join("file-name-90210"), "").unwrap();
    plant_value(home);
    for folder in [home, &on_server] {
        let programs = home.join("programs");
        let planted = format!("export PLANTED={PLANTED_VALUE}");
        ssh_stand_in::write_start_files(folder, &programs, &planted);
    }
}

fn secret_after(stream: &str, start: &str) -> String {
    let after = stream.split(start).nth(1).unwrap();
    after.split(';').next().unwrap().into()
}

fn check_what_travels_to_and_from_a_server(prepare_home: fn(&Path)) {
    let record = RecordedOutput::default();
    let tester = stand_in::start(StandIn {
        record: Arc::clone(&record),
        prepare_home,
        ..StandIn::of(ShellId::Zsh, "#!/bin/sh\nexec /bin/zsh \"$@\"\n")
    });
    let folders = PersonalFolders::in_home(&tester.home);
    folders.create().unwrap();
    let running_log = logging::start(&folders).unwrap();
    tester.wait_for_command_line();
    tester.enter(&format!("ssh me-90210@{PRIVATE_SERVER}"));
    wait_for_server(&tester, Some(PRIVATE_SERVER));
    let expected_prompt = format!("user-90210@{PRIVATE_SERVER} ~\n");
    assert!(tester.command_line().starts_with(&expected_prompt));
    tester.ask_text("cat file-na");
    tester.wait_for_typed("cat file-na");
    tester.press_named(NamedKey::Tab);
    tester.wait_for_typed("cat file-name-90210");
    tester.press_named(NamedKey::Enter);
    tester.wait_for_output("cat file-name-90210");
    tester.wait_for_command_line();
    ssh_stand_in::cut_connection(&tester, PRIVATE_SERVER);
    wait_for_server(&tester, None);
    log::logger().flush();
    drop(running_log);

    let stream = String::from_utf8_lossy(&record.lock().unwrap()).into_owned();
    let secret_here = secret_after(&stream, "\x1b]9278;");
    let secret_there = secret_after(&stream, ";there;");
    let number = secret_after(&stream, ";connecting;");
    let typed = ssh_stand_in::note_of(&tester, PRIVATE_SERVER, "typed");
    let start = ssh_stand_in::note_of(&tester, PRIVATE_SERVER, "started-with");
    let log_text = text_of_files_in(&folders.logs());
    assert!(!stream.contains(PLANTED_VALUE));
    assert!(typed.contains("omegaterm-begin") && start.contains(&number));
    for secret in [secret_here, secret_there] {
        assert_eq!(secret.len(), 32);
        assert!(!typed.contains(&secret) && !start.contains(&secret));
        assert!(!log_text.contains(&secret));
    }
    assert!(!start.contains("PROMPT") && !start.contains("OMEGATERM_"));
    assert!(!log_text.contains("90210"), "{log_text}");
}

#[test]
fn a_server_with_bash_learns_no_secret_and_nothing_of_it_is_logged() {
    check_what_travels_to_and_from_a_server(|home| prepare_private_server(home, "/bin/bash"));
}

#[test]
fn a_server_with_zsh_learns_no_secret_and_nothing_of_it_is_logged() {
    check_what_travels_to_and_from_a_server(|home| prepare_private_server(home, "/bin/zsh"));
}

#[test]
fn only_the_person_can_read_the_files_of_a_shell_elsewhere() {
    use std::os::unix::fs::PermissionsExt;

    const EVERYONE_ELSE: u32 = 0o077;
    let tester = stand_in::start(StandIn {
        prepare_home: prepare_linux_with_bash,
        ..StandIn::of(ShellId::Wsl("Ubuntu".into()), RECORDS_WHAT_IS_TYPED)
    });
    tester.wait_for_command_line();
    let private_folder = fs::read_dir(tester.home.join("linux/tmp")).unwrap().next();
    let private_folder = private_folder.unwrap().unwrap().path();
    let files = fs::read_dir(&private_folder).unwrap();
    let paths = files.map(|file| file.unwrap().path());
    for path in paths.chain([private_folder.clone()]) {
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & EVERYONE_ELSE, 0, "{}", path.display());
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
