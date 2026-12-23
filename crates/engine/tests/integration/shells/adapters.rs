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
use omegaterm_engine::shells::remote::adapter::RemoteShell;
use omegaterm_engine::shells::remote::connection::{AfterConnection, EndedConnection};
use omegaterm_engine::shells::remote::start::LoginShell;
use tempfile::TempDir;

const SECRET: &str = "s3cret";

pub fn setup_for(shell: ShellId, scripts: &Path) -> ShellSetup {
    ShellSetup {
        shell: ShellDescription {
            id: shell,
            program: PathBuf::from("/programs/shell"),
        },
        folder: "/start".into(),
        home: "/home".into(),
        messages: "/messages".into(),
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

fn scripts() -> PathBuf {
    BundledFolders::of_current_program()
        .unwrap()
        .shell_scripts()
}

fn arguments_of(shell: ShellId) -> Vec<String> {
    arguments_from(adapter_for(setup_for(shell, &scripts())))
}

fn expect_the_function_for_ssh(messages: &Path) {
    let read = |name: &str| fs::read_to_string(messages.join(name)).unwrap();
    assert!(read("ssh.sh").contains("function ssh"));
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
    expect_the_function_for_ssh(messages.path());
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
    expect_the_function_for_ssh(messages.path());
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
    assert_eq!(arguments_of(ShellId::Fish), ["--login", "-i"]);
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
    assert_eq!(typed_for(LoginShell::Bash), b"\x0era%09b;\r");
    assert_eq!(typed_for(LoginShell::Zsh), b"\x0era%09b;");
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
    assert_eq!(typed, b"\x0ef3%20/home/me/ap;");
    assert_eq!(zsh.completions(), CompletionSource::Elsewhere);
    assert_eq!(
        zsh.change_folder(Path::new(r"\home\me")),
        "cd -- '/home/me'"
    );
    assert!(zsh.launch().is_err());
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
