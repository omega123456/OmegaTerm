use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use omegaterm_engine::contract::activity::ExitStatus;
use omegaterm_engine::contract::shells::{ShellDescription, ShellId};
use omegaterm_engine::folders::BundledFolders;
use omegaterm_engine::shells::adapter::{
    CommandPainter, CompletionQuestion, CompletionSource, ShellAdapter, ShellCommand, ShellSetup,
    adapter_for,
};
use omegaterm_engine::shells::plain::PlainShell;
use omegaterm_engine::shells::remote::adapter::{RemoteShell, adapter_elsewhere};
use omegaterm_engine::shells::remote::connection::{AfterConnection, EndedConnection};
use omegaterm_engine::shells::remote::questions::{Marker, MarkerChange, Question};
use omegaterm_engine::shells::remote::start::LoginShell;
use tempfile::TempDir;

const SECRET: &str = "s3cret";
const LONGEST_LINE: usize = 1000;

pub fn setup_for(shell: ShellId, scripts: &Path) -> ShellSetup {
    ShellSetup {
        shell: ShellDescription {
            id: shell,
            program: PathBuf::from("/programs/shell"),
        },
        folder: "/start".into(),
        home: "/home".into(),
        messages: "/messages".into(),
        conversations: "/conversations".into(),
        scripts: scripts.into(),
        secret: SECRET.into(),
        receive_link: Arc::new(|_| {}),
    }
}

fn command_of(text: &str) -> ShellCommand {
    ShellCommand {
        text: text.into(),
        painted: String::new(),
    }
}

#[test]
fn busybox_wraps_every_line_and_asks_before_sending_another_part() {
    const MAX_TYPED_BYTES: usize = 902;
    let mut shell = adapter_elsewhere(LoginShell::BusyBox, PathBuf::from("/home"));
    let long = "echo 'abc'\n".repeat(LONGEST_LINE);
    for command in ["", "echo ok", long.as_str()] {
        let mut line = shell.submit(&command_of(command)).unwrap();
        while shell.has_waiting_lines() {
            assert!(line.starts_with(b"\x15omegaterm_part '"));
            assert!(line.len() <= MAX_TYPED_BYTES);
            line = shell.next_lines().unwrap();
        }
        assert!(line.starts_with(b"\x15omegaterm_try_command '"));
        assert!(line.len() <= MAX_TYPED_BYTES);
        assert!(line.ends_with(b"}\r"));
    }
    assert!(shell.ask(&Question::ReadChanges { number: 1 }).is_none());
    let files = Question::ListFiles {
        number: 1,
        start_of_path: String::new(),
    };
    let query = shell.ask(&files).unwrap();
    assert!(query.starts_with(b"\x15omegaterm_query '"));
}

fn scripts() -> PathBuf {
    BundledFolders::of_current_program()
        .unwrap()
        .shell_scripts()
}

fn arguments_of(shell: ShellId) -> Vec<String> {
    arguments_from(adapter_for(setup_for(shell, &scripts())))
}

fn expect_the_functions_that_follow_the_person(messages: &Path) {
    let read = |name: &str| fs::read_to_string(messages.join(name)).unwrap();
    assert!(read("following.sh").contains("omegaterm_announce()"));
    assert!(read("ssh.sh").contains("function ssh"));
    let switch_user = read("switch-user.sh");
    assert!(switch_user.contains("function sudo") && switch_user.contains("function su "));
    let start = read("ssh-start");
    assert!(start.starts_with("exec sh -c '") && start.ends_with("'\n"));
    assert!(start.contains("NUMBER") && !start.contains(SECRET));
    assert_eq!(start.lines().count(), 1);
}

#[test]
fn zsh_starts_with_a_folder_that_leads_to_the_persons_own_files() {
    let messages = TempDir::new().unwrap();
    let mut setup = setup_for(ShellId::Zsh, &scripts());
    setup.messages = messages.path().into();
    let mut zsh = adapter_for(setup);
    let command = zsh.launch().unwrap();
    let start_folder = messages.path().join("zsh");
    assert_eq!(command.get_env("ZDOTDIR"), Some(start_folder.as_os_str()));
    assert_eq!(
        command.get_env("OMEGATERM_SECRET"),
        Some(OsStr::new(SECRET))
    );
    for file in [".zshenv", ".zprofile", ".zshrc", "hooks.zsh"] {
        assert!(start_folder.join(file).is_file(), "{file}");
    }
    expect_the_functions_that_follow_the_person(messages.path());
    assert_eq!(zsh.submit(&command_of("ls")).unwrap(), b"\x1b[92781~");
    assert_eq!(zsh.change_folder(Path::new("/a'b")), r"cd -- '/a'\''b'");
}

#[test]
fn bash_finds_its_secret_in_a_file_and_not_among_its_variables() {
    let messages = TempDir::new().unwrap();
    let mut setup = setup_for(ShellId::Bash, &scripts());
    setup.messages = messages.path().into();
    let command = adapter_for(setup).launch().unwrap();
    assert_eq!(command.get_env("OMEGATERM_SECRET"), None);
    assert_eq!(
        command.get_env("OMEGATERM_FOLDER"),
        Some(messages.path().as_os_str())
    );
    expect_the_functions_that_follow_the_person(messages.path());
    let secret = fs::read_to_string(messages.path().join("secret")).unwrap();
    assert_eq!(secret, "s3cret\n");
    let hooks = command.get_argv()[2].to_string_lossy();
    assert!(hooks.ends_with("hooks.bash"));
}

#[test]
fn bash_gets_control_characters_as_text() {
    let mut bash = adapter_for(setup_for(ShellId::Bash, &scripts()));
    let typed = bash.submit(&command_of("a\n\tb\n~")).unwrap();
    assert_eq!(typed, b"\x15a\x16\n\x16\tb\x16\n~\r");
    assert_eq!(bash.painter(), CommandPainter::Engine);
}

#[test]
fn plain_terminals_start_without_hooks() {
    assert_eq!(arguments_of(ShellId::GitBash), ["--login", "-i"]);
    let mut plain = adapter_for(setup_for(ShellId::GitBash, &scripts()));
    let command = plain.launch().unwrap();
    assert_eq!(command.get_env("OMEGATERM_SECRET"), None);
    assert_eq!(
        command.get_env("TERM_PROGRAM"),
        Some(OsStr::new("omegaTerm"))
    );
    assert_eq!(plain.submit(&command_of("ls")).unwrap(), b"ls\r");
    assert_eq!(plain.change_folder(Path::new("/a b")), "cd '/a b'");
}

#[test]
fn fish_loads_the_script_after_the_persons_own_files_and_keeps_its_variables() {
    let messages = TempDir::new().unwrap();
    let folder = messages.path().join("a person's folder");
    fs::create_dir(&folder).unwrap();
    let mut setup = setup_for(ShellId::Fish, Path::new("/scripts"));
    setup.messages.clone_from(&folder);
    let mut fish = adapter_for(setup);

    let command = fish.launch().unwrap();

    let arguments: Vec<_> = command.get_argv().iter().skip(1).collect();
    let quoted_folder = folder.to_string_lossy().replace('\'', r"\'");
    let start =
        format!("set --global omegaterm_folder '{quoted_folder}'; source '/scripts/hooks.fish'");
    assert_eq!(arguments, ["--login", "-i", "--init-command", &start]);
    assert_eq!(command.get_env("OMEGATERM_SECRET"), None);
    assert_eq!(command.get_env("OMEGATERM_FOLDER"), None);
    let secret = fs::read_to_string(folder.join("secret")).unwrap();
    assert_eq!(secret, "s3cret\n");
    assert_eq!(fish.submit(&command_of("ls")).unwrap(), b"ls\r");
    assert_eq!(fish.change_folder(Path::new("/a'b")), r"cd '/a\'b'");
}

#[test]
fn only_fish_tells_when_its_first_prompt_appears() {
    for (shell, tells_it) in [(ShellId::Fish, true), (ShellId::GitBash, false)] {
        let adapter = adapter_for(setup_for(shell, &scripts()));
        assert_eq!(adapter.reports_first_prompt(), tells_it);
    }
}

#[test]
fn fish_may_send_only_the_messages_of_its_own_script() {
    let fish = adapter_for(setup_for(ShellId::Fish, &scripts()));
    for kind in ["first-prompt", "command", "command-ended"] {
        assert!(fish.may_send(kind), "{kind}");
    }
    for kind in ["ready", "names", "typed", "connecting", "switching"] {
        assert!(!fish.may_send(kind), "{kind}");
    }
}

fn setup_for_ubuntu(folder: &str) -> ShellSetup {
    ShellSetup {
        folder: folder.into(),
        ..setup_for(ShellId::Wsl("Ubuntu".into()), &scripts())
    }
}

fn arguments_from(mut adapter: Box<dyn ShellAdapter>) -> Vec<String> {
    let command = adapter.launch().unwrap();
    let arguments = command.get_argv().iter().skip(1);
    arguments
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect()
}

#[test]
fn a_distribution_starts_with_the_small_script_in_a_folder_that_windows_knows() {
    for (folder, given_to_windows) in [("/home/me/api", "~"), (r"C:\Users\me", r"C:\Users\me")] {
        let arguments = arguments_from(adapter_for(setup_for_ubuntu(folder)));
        let expected = [
            "--distribution",
            "Ubuntu",
            "--cd",
            given_to_windows,
            "--exec",
            "sh",
            "-c",
        ];
        assert_eq!(arguments[..expected.len()], expected);
        assert_eq!(arguments.len(), expected.len() + 1);
        assert!(!arguments.concat().contains("/home/me/api"));
    }
}

#[test]
fn a_distribution_without_the_script_starts_as_a_plain_terminal() {
    let plain = Box::new(PlainShell::new(setup_for_ubuntu("/home/me/api")));
    assert_eq!(
        arguments_from(plain),
        ["--distribution", "Ubuntu", "--cd", "/home/me/api"]
    );
}

#[test]
fn a_shell_elsewhere_gets_commands_the_way_it_understands() {
    let typed_for = |login_shell| {
        RemoteShell::new(login_shell, "/home/me".into())
            .submit(&command_of("a\tb"))
            .unwrap()
    };
    assert_eq!(typed_for(LoginShell::OldBash), b"\x15a\x16\tb\r");
    assert_eq!(typed_for(LoginShell::Bash), b"\x0er%61%09b;\r");
    assert_eq!(typed_for(LoginShell::Zsh), b"\x0er%61%09b;");
}

#[test]
fn the_escape_key_of_ssh_never_begins_a_line_that_is_typed_to_a_server() {
    for login_shell in [LoginShell::OldBash, LoginShell::Bash, LoginShell::Zsh] {
        let mut shell = RemoteShell::new(login_shell, "/home/me".into());
        let typed = shell.submit(&command_of("cat <<END\n~.\nEND")).unwrap();
        let typed = String::from_utf8(typed).unwrap();
        assert!(
            !typed.contains("\n~") && !typed.contains("\r~"),
            "{typed:?}"
        );
    }
}

fn after(status: i32, connects_again: bool) -> AfterConnection {
    AfterConnection {
        connects_again,
        ..AfterConnection::without_a_line(EndedConnection {
            number: String::new(),
            status: ExitStatus(status),
        })
    }
}

#[test]
fn a_shell_is_answered_only_when_it_waits_for_an_answer_after_ssh() {
    let mut zsh = adapter_for(setup_for(ShellId::Zsh, &scripts()));
    for status in [0, 146, 148, 255, -1] {
        assert_eq!(zsh.go_on_after_connection(&after(status, false)), b"");
    }
    for status in [1, 127, 128] {
        let answer = zsh.go_on_after_connection(&after(status, false));
        assert_eq!(answer, b"omegaterm-done\r");
    }
    let answer = zsh.go_on_after_connection(&after(1, true));
    assert_eq!(answer, b"omegaterm-again\r");
}

#[test]
fn a_shell_elsewhere_is_asked_for_files_by_typing() {
    let mut zsh = RemoteShell::new(LoginShell::Zsh, "/home/me".into());
    let question = CompletionQuestion {
        number: 3,
        text: "cat ~/ap and more",
        cursor: 8,
    };
    let typed = zsh.ask_for_completions(question).unwrap();
    assert_eq!(typed, b"\x0ef%33%20/home/me/ap;");
    assert_eq!(zsh.completions(), CompletionSource::Elsewhere);
    assert_eq!(
        zsh.change_folder(Path::new(r"\home\me")),
        "cd -- '/home/me'"
    );
    assert!(zsh.launch().is_err());
}

fn dash_elsewhere() -> Box<dyn ShellAdapter> {
    adapter_elsewhere(LoginShell::Sh, "/home/me".into())
}

fn all_lines(shell: &mut Box<dyn ShellAdapter>, command: &str) -> Vec<String> {
    let mut lines = vec![shell.submit(&command_of(command)).unwrap()];
    while shell.has_waiting_lines() {
        lines.extend(shell.next_lines());
    }
    let lines = lines.into_iter();
    lines.map(|line| String::from_utf8(line).unwrap()).collect()
}

#[test]
fn a_simple_shell_gets_one_line_after_another() {
    let mut dash = dash_elsewhere();
    let lines = all_lines(&mut dash, "cat <<END\n~.\n\nEND");
    assert_eq!(
        lines,
        ["\x15cat <<END\r", "\x15~.\r", "\x15\r", "\x15END\r"]
    );
    assert_eq!(dash.next_lines(), None);
    assert_eq!(all_lines(&mut dash, ""), ["\x15\r"]);

    dash.submit(&command_of("one\ntwo")).unwrap();
    dash.forget_waiting_lines();
    assert!(!dash.has_waiting_lines());
    assert_eq!(dash.next_lines(), None);
}

#[test]
fn a_command_that_can_not_be_typed_into_a_simple_shell_goes_in_parts() {
    let begin = r"{ omegaterm_answer \";
    let end = r#" && :; } 2>/dev/null; eval "$omegaterm_command""#;
    let mut dash = dash_elsewhere();
    for (command, encoded) in [("a\tb", r"ra\0011b"), ("é", r"r\0303\0251")] {
        let part = format!("'{encoded}'\\");
        let expected = [begin, &part, end].map(|line| format!("\x15{line}\r"));
        assert_eq!(all_lines(&mut dash, command), expected);
    }
    let lines = all_lines(&mut dash, &"long word ".repeat(300));
    assert!(lines.len() > 5);
    assert!(lines.iter().all(|line| line.len() < LONGEST_LINE));
}

#[test]
fn a_simple_shell_is_asked_with_a_command_that_keeps_the_status() {
    let mut dash = dash_elsewhere();
    let question = CompletionQuestion {
        number: 3,
        text: "cat ~/a\\ b",
        cursor: 10,
    };
    let typed = dash.ask_for_completions(question).unwrap();
    let expected = r"{ omegaterm_answer 'f3\0040/home/me/a\0040b' && :; } 2>/dev/null";
    assert_eq!(typed, format!("\x15{expected}\r").into_bytes());
    let change = MarkerChange {
        number: 4,
        marker: Marker {
            name: "plain-ssh",
            is_on: true,
        },
    };
    let typed = dash.ask(&Question::SwitchMarker(change)).unwrap();
    let expected = r"{ omegaterm_answer 'm4\0040on\0040plain-ssh' && :; } 2>/dev/null";
    assert_eq!(typed, format!("\x15{expected}\r").into_bytes());
}

#[test]
fn a_question_that_is_too_long_for_a_simple_shell_is_not_asked() {
    let text = format!("cat {}", "folder/".repeat(200));
    let question = CompletionQuestion {
        number: 3,
        text: &text,
        cursor: text.len(),
    };
    assert_eq!(dash_elsewhere().ask_for_completions(question), None);
}

#[test]
fn a_simple_shell_behaves_like_other_shells_elsewhere() {
    let mut dash = dash_elsewhere();
    assert!(dash.launch().is_err());
    assert_eq!(dash.painter(), CommandPainter::Engine);
    assert_eq!(dash.completions(), CompletionSource::Elsewhere);
    assert_eq!(dash.change_folder(Path::new("/a b")), "cd -- '/a b'");
    assert!(!dash.reports_running_commands());
    assert!(adapter_elsewhere(LoginShell::Bash, "/home/me".into()).reports_running_commands());
}

#[test]
fn a_shell_of_this_computer_is_not_asked_by_typing() {
    let zsh = adapter_for(setup_for(ShellId::Zsh, &scripts()));
    let question = Question::RunCommand("ls".into());
    assert_eq!(zsh.ask(&question), None);
    assert!(!zsh.has_waiting_lines());
}

#[test]
fn a_distribution_that_is_starting_takes_no_command() {
    let mut starting = adapter_for(setup_for_ubuntu("/home/me"));
    assert!(starting.submit(&command_of("ls")).is_err());
    assert_eq!(starting.completions(), CompletionSource::Elsewhere);
    assert_eq!(starting.change_folder(Path::new("/a b")), "cd -- '/a b'");
}

#[test]
fn cmd_reports_its_folder_through_the_prompt() {
    let mut cmd = adapter_for(setup_for(ShellId::Cmd, &scripts()));
    let command = cmd.launch().unwrap();
    let prompt = command.get_env("PROMPT").unwrap().to_string_lossy();
    assert_eq!(prompt, "$P$G$E]9278;s3cret;prompt;$P\x07");
    assert_eq!(cmd.completions(), CompletionSource::Files);
    assert_eq!(cmd.clear_screen_command(), Some("cls"));
    assert_eq!(cmd.change_folder(Path::new("/a b")), "cd /d \"/a b\"");
}
