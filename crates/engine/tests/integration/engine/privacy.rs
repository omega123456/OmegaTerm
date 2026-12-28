use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use omegaterm_engine::agents::hooks::reporter::REPORTS_VARIABLE;
use omegaterm_engine::contract::input::NamedKey;
use omegaterm_engine::contract::requests::{PaneRequest, ScrollMove};
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::contract::snapshot::PaneSize;
use omegaterm_engine::folders::PersonalFolders;
use omegaterm_engine::logging;

use super::pane_tester::{PaneTester, Plan, usual_settings};
use super::ssh_sessions::wait_until_coloured;
use super::ssh_stand_in::{self, Server, wait_for_server};
use super::stand_in::{self, RecordedOutput, StandIn};
use super::user_stand_ins::{self, TidyTester, User};

const HIGH_PANE: PaneSize = PaneSize {
    columns: 100,
    rows: 200,
};
const PLANTED_VALUE: &str = "planted-secret-value-90210";

fn plant_value(home: &Path) {
    let text = format!("export PLANTED={PLANTED_VALUE}\n");
    for file in [".zshrc", ".bash_profile", ".profile"] {
        fs::write(home.join(file), &text).unwrap();
    }
}

fn start_planted_pane(shell: ShellId) -> PaneTester {
    let tester = PaneTester::start(Plan {
        prepare_home: plant_value,
        size: HIGH_PANE,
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
    let mut settings = usual_settings();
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

fn prepare_linux_with_sh(home: &Path) {
    prepare_linux(home);
    fs::write(home.join("linux/shell"), "/bin/sh").unwrap();
}

fn prepare_linux_with_dash(home: &Path) {
    prepare_linux(home);
    fs::write(home.join("linux/shell"), "/bin/dash").unwrap();
}

#[test]
fn sh_elsewhere_sends_no_value_and_is_told_no_secret() {
    check_what_travels_to_and_from_linux(prepare_linux_with_sh);
}

#[test]
fn dash_elsewhere_sends_no_value_and_is_told_no_secret() {
    check_what_travels_to_and_from_linux(prepare_linux_with_dash);
}

#[test]
fn bash_elsewhere_sends_no_value_and_is_told_no_secret() {
    check_what_travels_to_and_from_linux(prepare_linux_with_bash);
}

#[test]
fn zsh_elsewhere_sends_no_value_and_is_told_no_secret() {
    check_what_travels_to_and_from_linux(prepare_linux_with_zsh);
}

fn prepare_zsh_with(home: &Path, options: &str) {
    prepare_linux_with_zsh(home);
    let text = format!("{options}\nexport PLANTED={PLANTED_VALUE}\nPROMPT='[mine] > '\n");
    for folder in [home, &home.join("linux")] {
        fs::write(folder.join(".zshrc"), &text).unwrap();
    }
}

fn check_that_zsh_shows_its_prompt_but_no_value(stand_in: StandIn<'_>) {
    let record = Arc::clone(&stand_in.record);
    let mut settings = usual_settings();
    settings.general.shell_prompt = true;
    let tester = stand_in::start(StandIn {
        settings,
        ..stand_in
    });
    tester.wait_for_command_line();
    tester.run("alias new_alias='echo fresh'");
    wait_until_coloured(&tester, "new_alias", "fish_color_command");
    tester.run("new_alias");
    let output = tester.output();
    assert!(output.contains("\nfresh\n"), "{output}");
    let prompt = tester.command_line();
    assert!(prompt.starts_with("[mine] >"), "{prompt}");
    let stream = String::from_utf8_lossy(&record.lock().unwrap()).into_owned();
    assert!(!stream.contains(PLANTED_VALUE), "{stream}");
    assert!(!stream.contains("bad pattern"), "{stream}");
}

macro_rules! zsh_with_patterns_in_values {
    ($($name:ident: $options:literal),+ $(,)?) => {
        $(
            mod $name {
                use super::*;

                fn prepare(home: &Path) {
                    prepare_zsh_with(home, $options);
                }

                #[test]
                fn zsh_here_shows_its_prompt_and_new_aliases_but_no_value() {
                    check_that_zsh_shows_its_prompt_but_no_value(StandIn {
                        prepare_home: prepare,
                        ..StandIn::of(ShellId::Zsh, "#!/bin/sh\nexec /bin/zsh \"$@\"\n")
                    });
                }

                #[test]
                fn zsh_elsewhere_shows_its_prompt_and_new_aliases_but_no_value() {
                    check_that_zsh_shows_its_prompt_but_no_value(StandIn {
                        prepare_home: prepare,
                        ..StandIn::of(ShellId::Wsl("Ubuntu".into()), RECORDS_WHAT_IS_TYPED)
                    });
                }
            }
        )+
    };
}

zsh_with_patterns_in_values! {
    with_patterns_in_values: "setopt glob_subst",
    as_sh: "emulate sh",
    as_ksh: "emulate ksh",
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
    tester.enter(&format!("ssh -i \"$PLANTED\" me-90210@{PRIVATE_SERVER}"));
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
    let announcement = stream.split(";connecting;").nth(1).unwrap();
    let announcement = announcement.split('\x07').next().unwrap();
    assert!(announcement.ends_with(";me-90210;i"), "{announcement}");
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
    let other_variables = start.replace(REPORTS_VARIABLE, "");
    assert!(!start.contains("PROMPT") && !other_variables.contains("OMEGATERM_"));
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
fn a_server_with_dash_learns_no_secret_and_nothing_of_it_is_logged() {
    check_what_travels_to_and_from_a_server(|home| prepare_private_server(home, "/bin/dash"));
}

const PRIVATE_USER: &str = "other-90210";

fn prepare_private_users(home: &Path) {
    prepare_private_server(home, "/bin/zsh");
    user_stand_ins::install(home);
    let server = ssh_stand_in::server_home(home, PRIVATE_SERVER);
    let planted = format!("export PLANTED={PLANTED_VALUE}");
    for folder in [home, &server] {
        user_stand_ins::write_start_files(home, folder, &planted);
    }
    let user = User {
        name: PRIVATE_USER,
        login_shell: "/bin/bash",
    };
    user_stand_ins::add_user(home, &user);
    let own_home = user_stand_ins::home_of(home, PRIVATE_USER);
    user_stand_ins::write_start_files(home, &own_home, &planted);
}

fn secrets_in(stream: &str) -> Vec<String> {
    let announcements = stream.split(";there;").skip(1);
    let secrets = announcements.map(|text| text.split(';').next().unwrap().into());
    secrets
        .chain([secret_after(stream, "\x1b]9278;")])
        .collect()
}

fn enter_and_wait_for_prompt(tester: &PaneTester, call: &str, prompt: &str) {
    tester.enter(call);
    tester.wait_until(&format!("the prompt is {prompt}"), |tester| {
        tester.command_line().starts_with(prompt)
    });
}

#[test]
fn another_user_is_told_no_secret_and_nothing_of_it_is_logged() {
    let record = RecordedOutput::default();
    let tester = TidyTester(stand_in::start(StandIn {
        record: Arc::clone(&record),
        prepare_home: prepare_private_users,
        ..StandIn::of(ShellId::Zsh, "#!/bin/sh\nexec /bin/zsh \"$@\"\n")
    }));
    let folders = PersonalFolders::in_home(&tester.home);
    folders.create().unwrap();
    let running_log = logging::start(&folders).unwrap();
    tester.wait_for_command_line();
    tester.enter(&format!("ssh {PRIVATE_SERVER}"));
    wait_for_server(&tester, Some(PRIVATE_SERVER));
    let call = format!("su - {PRIVATE_USER}");
    enter_and_wait_for_prompt(&tester, &call, PRIVATE_USER);
    let start_folder = user_stand_ins::start_folders(&tester).pop().unwrap();
    let start_file = fs::read_to_string(start_folder.join("start")).unwrap();
    let private_files = files_of(&user_stand_ins::home_of(&tester.home, PRIVATE_USER).join("tmp"));
    enter_and_wait_for_prompt(&tester, "exit", "user-90210");
    log::logger().flush();
    drop(running_log);

    let stream = String::from_utf8_lossy(&record.lock().unwrap()).into_owned();
    let typed = ssh_stand_in::note_of(&tester, PRIVATE_SERVER, "typed");
    let calls = user_stand_ins::calls(&tester, "runs").join("\n");
    let log_text = text_of_files_in(&folders.logs());
    let secrets = secrets_in(&stream);
    assert_eq!(secrets.len(), 3);
    assert_eq!(typed.matches("omegaterm-begin\r").count(), 2);
    for secret in secrets {
        assert_eq!(secret.len(), 32);
        for text in [&typed, &calls, &log_text, &start_file] {
            assert!(!text.contains(&secret), "{text}");
        }
    }
    assert!(start_file.contains("]9278\\;$1\\;there"), "{start_file}");
    assert!(!stream.contains(PLANTED_VALUE) && !log_text.contains("90210"));
    private_files.iter().for_each(expect_private);
}

#[test]
fn only_the_person_can_read_the_files_of_a_shell_elsewhere() {
    for prepare_home in [prepare_linux_with_bash, prepare_linux_with_dash] {
        check_that_private_files_are_private(prepare_home);
    }
}

fn check_that_private_files_are_private(prepare_home: fn(&Path)) {
    let tester = stand_in::start(StandIn {
        prepare_home,
        ..StandIn::of(ShellId::Wsl("Ubuntu".into()), RECORDS_WHAT_IS_TYPED)
    });
    tester.wait_for_command_line();
    let private_files = files_of(&tester.home.join("linux/tmp"));
    private_files.iter().for_each(expect_private);
}

fn files_of(temporary_folder: &Path) -> Vec<PrivateFile> {
    let private_folder = fs::read_dir(temporary_folder).unwrap().next();
    let private_folder = private_folder.unwrap().unwrap().path();
    let files = fs::read_dir(&private_folder).unwrap();
    let paths = files.map(|file| file.unwrap().path());
    let files = paths
        .chain([private_folder.clone()])
        .map(|path| PrivateFile {
            mode: fs::metadata(&path).unwrap().permissions().mode(),
            path,
        });
    files.collect()
}

struct PrivateFile {
    path: PathBuf,
    mode: u32,
}

fn expect_private(file: &PrivateFile) {
    const EVERYONE_ELSE: u32 = 0o077;
    assert_eq!(file.mode & EVERYONE_ELSE, 0, "{}", file.path.display());
}

pub fn text_of_files_in(folder: &Path) -> String {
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
