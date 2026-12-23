use std::path::{Path, PathBuf};

use omegaterm_engine::contract::activity::ExitStatus;
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::folders::BundledFolders;
use omegaterm_engine::shells::names::{NamesInParts, NamesPart};
use omegaterm_engine::shells::remote::connection::{EndedConnection, StartedConnection};
use omegaterm_engine::shells::remote::linux_folder::{WantedFolder, linux_folder};
use omegaterm_engine::shells::remote::questions::{
    Marker, MarkerChange, Question, ShellAnswer, ShellChoices,
};
use omegaterm_engine::shells::remote::start::{
    Announcement, Hooks, LoginShell, for_any_login_shell, start_command,
};
use omegaterm_engine::terminal::messages::Message;
use tempfile::TempDir;

const HOME: &str = "/people/me";

fn linux_text(folder: &str) -> Option<String> {
    linux_folder(Path::new(folder)).map(|folder| folder.to_string_lossy().into_owned())
}

fn start_folder(shell: &ShellId, folder: &Path) -> PathBuf {
    WantedFolder {
        shell,
        folder,
        otherwise: Path::new(HOME),
    }
    .start_folder()
}

fn ubuntu() -> ShellId {
    ShellId::Wsl("Ubuntu".into())
}

#[test]
fn a_saved_linux_folder_is_written_the_linux_way() {
    for saved in ["/home/me/api", r"\home\me\api"] {
        assert_eq!(linux_text(saved).as_deref(), Some("/home/me/api"));
    }
    for root in ["/", r"\"] {
        assert_eq!(linux_text(root).as_deref(), Some("/"));
    }
    assert_eq!(linux_text("/home/me/a:b").as_deref(), Some("/home/me/a:b"));
}

#[test]
fn a_windows_folder_is_no_linux_folder() {
    let windows_folders = [r"C:\Users\me\api", "c:/Users/me", r"\\server\share", ""];
    for saved in windows_folders {
        assert_eq!(linux_text(saved), None, "{saved}");
    }
}

#[test]
fn a_linux_shell_starts_in_its_folder_although_this_computer_lacks_it() {
    let folder = start_folder(&ubuntu(), Path::new(r"\home\me\api"));
    assert_eq!(folder.to_string_lossy(), "/home/me/api");
}

#[test]
fn a_missing_folder_of_this_computer_is_replaced() {
    let missing = Path::new(r"C:\missing\folder");
    assert_eq!(start_folder(&ubuntu(), missing), Path::new(HOME));
    let missing = Path::new("/missing/folder");
    assert_eq!(start_folder(&ShellId::GitBash, missing), Path::new(HOME));
}

#[test]
fn an_existing_folder_of_this_computer_stays_as_it_is() {
    let existing = TempDir::new().unwrap();
    assert_eq!(
        start_folder(&ShellId::GitBash, existing.path()),
        existing.path()
    );
    #[cfg(windows)]
    assert_eq!(start_folder(&ubuntu(), existing.path()), existing.path());
}

const NUMBER: &str = "0123456789abcdef0123456789abcdef";
const SECRET: &str = "fedcba9876543210fedcba9876543210";
const LONGEST_LINE: usize = 1000;
const ESCAPE_KEY_OF_SSH: char = '~';

fn scripts() -> PathBuf {
    BundledFolders::of_current_program()
        .unwrap()
        .shell_scripts()
}

fn message(kind: &str, body: &str) -> Message {
    Message {
        secret: NUMBER.into(),
        kind: kind.into(),
        body: body.into(),
    }
}

fn hooks_for<'session>(scripts: &'session Path, login_shell: LoginShell) -> Hooks<'session> {
    Hooks {
        scripts,
        login_shell,
        folder: None,
        choices: ShellChoices::default(),
    }
}

fn typed_lines(hooks: &Hooks<'_>) -> Vec<String> {
    let typed = String::from_utf8(hooks.typed().unwrap()).unwrap();
    let lines = typed.strip_suffix('\r').unwrap().split('\r');
    lines.map(Into::into).collect()
}

#[test]
fn the_start_command_passes_through_every_shell_and_holds_only_a_number() {
    let command = start_command(&scripts(), NUMBER).unwrap();
    for unwanted in [
        "'", "\"", "\n", "\r", "!", "\\\\", "hooks", "PROMPT", "REPLY",
    ] {
        assert!(!command.contains(unwanted), "{unwanted:?} in {command}");
    }
    let announcement = format!("\x1b]9278\\;{NUMBER}\\;there");
    assert_eq!(command.matches(&announcement).count(), 1);
    assert_eq!(command.matches(NUMBER).count(), 1);
    assert!(command.len() < LONGEST_LINE, "{}", command.len());
    assert_eq!(
        for_any_login_shell(&command),
        format!("exec sh -c '{command}'")
    );
}

#[test]
fn hooks_are_typed_in_short_printable_lines_between_two_marks() {
    let scripts = scripts();
    let long_folder = PathBuf::from(format!("/home/é's/{}", "long-name/".repeat(200)));
    for login_shell in [LoginShell::OldBash, LoginShell::Bash, LoginShell::Zsh] {
        let hooks = Hooks {
            folder: Some(&long_folder),
            ..hooks_for(&scripts, login_shell)
        };
        let lines = typed_lines(&hooks);
        assert_eq!(lines.first().unwrap(), "omegaterm-begin");
        assert_eq!(lines.last().unwrap(), "omegaterm-end");
        for line in &lines {
            let is_printable = line.chars().all(|letter| matches!(letter, ' '..='~'));
            assert!(is_printable && line.len() < LONGEST_LINE, "{line}");
            assert!(!line.starts_with(ESCAPE_KEY_OF_SSH), "{line}");
        }
    }
}

#[test]
fn each_login_shell_gets_its_own_files() {
    let scripts = scripts();
    let files_of = |hooks: &Hooks<'_>| -> Vec<String> {
        let lines = typed_lines(hooks).into_iter();
        lines
            .filter_map(|line| line.strip_prefix("omegaterm-file ").map(Into::into))
            .collect()
    };
    let bash = hooks_for(&scripts, LoginShell::Bash);
    assert_eq!(files_of(&bash), ["bashrc", "ssh.sh", "ssh-start"]);
    let zsh = Hooks {
        choices: ShellChoices {
            shows_shell_prompt: true,
            runs_ssh_plainly: true,
        },
        ..hooks_for(&scripts, LoginShell::Zsh)
    };
    let expected = [
        ".zshenv",
        ".zprofile",
        ".zshrc",
        "hooks.zsh",
        "ssh.sh",
        "ssh-start",
        "shell-prompt",
        "plain-ssh",
    ];
    assert_eq!(files_of(&zsh), expected);
    let other = hooks_for(&scripts, LoginShell::Other);
    assert_eq!(files_of(&other), Vec::<String>::new());
}

#[test]
fn missing_scripts_are_an_error() {
    let missing = Path::new("/missing");
    assert!(start_command(missing, NUMBER).is_err());
    assert!(hooks_for(missing, LoginShell::Zsh).typed().is_err());
}

#[test]
fn an_announcement_brings_the_secret_and_names_the_shell() {
    let announced = |shell: &str| {
        let body = format!("{SECRET};{shell};%6d%65;%2fhome%2fmy%20self");
        Announcement::read(&message("there", &body)).unwrap()
    };
    let shells = [
        ("bash", LoginShell::Bash),
        ("old bash", LoginShell::OldBash),
        ("zsh", LoginShell::Zsh),
        ("other", LoginShell::Other),
        ("anything", LoginShell::Other),
    ];
    for (name, login_shell) in shells {
        assert_eq!(announced(name).login_shell, login_shell);
    }
    let announcement = announced("zsh");
    assert_eq!(announcement.secret, SECRET);
    assert_eq!(announcement.user, "me");
    assert_eq!(announcement.home, Path::new("/home/my self"));
}

#[test]
fn an_announcement_without_a_good_secret_is_refused() {
    for secret in ["", "abc", "zedcba9876543210fedcba9876543210"] {
        let body = format!("{secret};zsh;me;/home/me");
        assert_eq!(Announcement::read(&message("there", &body)), None);
    }
    assert_eq!(Announcement::read(&message("there", SECRET)), None);
}

#[test]
fn questions_are_one_control_key_and_printable_text() {
    let run = Question::RunCommand("echo é;\n%".into());
    assert_eq!(run.typed(), b"\x0erecho%20%C3%A9%3B%0A%25;");
    let files = Question::ListFiles {
        number: 7,
        start_of_path: "a b/c".into(),
    };
    assert_eq!(files.typed(), b"\x0ef7%20a%20b/c;");
    let switched = |is_on| {
        let change = MarkerChange {
            number: 8,
            marker: Marker {
                name: "shell-prompt",
                is_on,
            },
        };
        Question::SwitchMarker(change).typed()
    };
    assert_eq!(switched(true), b"\x0em8%20on%20shell-prompt;");
    assert_eq!(switched(false), b"\x0em8%20off%20shell-prompt;");
}

#[test]
fn an_answer_has_the_number_of_its_question() {
    let answer = ShellAnswer::read(&message("answer", "7;a%20b;c/")).unwrap();
    assert_eq!(answer.number, 7);
    assert_eq!(answer.files, ["a b", "c/"]);
    assert_eq!(ShellAnswer::read(&message("answer", "x;a")), None);
}

#[test]
fn a_started_connection_names_the_server_and_brings_a_good_number() {
    let body = format!("{NUMBER};web%201;web1.example;2222;me");
    let started = StartedConnection::read(&message("connecting", &body)).unwrap();
    assert_eq!(started.number, NUMBER);
    assert_eq!(started.server.name.to_string(), "web 1");
    assert_eq!(started.server.host, "web1.example");
    assert_eq!(started.server.port, "2222");
    assert_eq!(started.server.user, "me");
    for bad in [";web1;web1;22;me", "short;web1;web1;22;me", NUMBER] {
        assert_eq!(StartedConnection::read(&message("connecting", bad)), None);
    }
}

#[test]
fn the_status_of_ssh_says_how_a_connection_ended() {
    let ended = |status: i32| {
        let body = format!("{NUMBER};{status}");
        EndedConnection::read(&message("disconnected", &body)).unwrap()
    };
    assert_eq!(ended(3).status, ExitStatus(3));
    let statuses = [-1, 0, 1, 128, 129, 146, 148, 255];
    let which = |is_so: fn(&EndedConnection) -> bool| -> Vec<i32> {
        let matching = statuses.into_iter().filter(|status| is_so(&ended(*status)));
        matching.collect()
    };
    assert_eq!(which(EndedConnection::was_lost), [255]);
    assert_eq!(which(EndedConnection::is_suspended), [146, 148]);
    assert_eq!(which(EndedConnection::may_be_a_refused_script), [1, 128]);
    let without_status = message("disconnected", NUMBER);
    assert_eq!(EndedConnection::read(&without_status), None);
}

fn add_names(names: &mut NamesInParts, body: &str) -> bool {
    NamesPart::read(&message("names", body)).is_some_and(|part| names.add(part))
}

#[test]
fn names_count_only_when_all_parts_have_arrived() {
    let mut names = NamesInParts::default();
    assert!(add_names(
        &mut names,
        "commands;1;last;greet;%5B;omegaterm_x"
    ));
    assert!(!add_names(&mut names, "programs;1;more;ls"));
    assert!(!names.all().commands.contains("ls"));
    assert!(add_names(&mut names, "programs;2;last;a%20b"));
    let all: Vec<String> = names.all().commands.into_iter().collect();
    assert_eq!(all, ["[", "a b", "greet", "ls"]);

    assert!(add_names(&mut names, "commands;1;last;wave"));
    let all: Vec<String> = names.all().commands.into_iter().collect();
    assert_eq!(all, ["a b", "ls", "wave"]);
}

#[test]
fn parts_in_a_wrong_order_change_nothing() {
    let mut names = NamesInParts::default();
    for body in [
        "programs;2;last;late",
        "programs;1;more;first",
        "programs;3;last;third",
        "programs;1;more;first",
        "commands;2;last;mixed",
        "unknown;1;last;name",
        "programs;x;last;name",
    ] {
        assert!(!add_names(&mut names, body), "{body}");
    }
    assert!(names.all().commands.is_empty());
}

#[cfg(unix)]
#[test]
fn programs_on_a_windows_drive_are_listed_without_looking_at_each_file() {
    let windows = TempDir::new().unwrap();
    for file in ["cmd.exe", "SORT.EXE", "code", "library.dll", "code.cmd"] {
        std::fs::write(windows.path().join(file), "").unwrap();
    }
    let script = "omegaterm_tell() { echo \"$1\"; }
        . \"$0\"
        omegaterm_begin_list programs
        omegaterm_add_windows_programs \"$1\"
        omegaterm_end_list
        for folder in /mnt/c/Windows /mnt/data/bin /usr/bin; do
            omegaterm_is_on_windows_drive $folder && echo $folder
        done";
    for shell in ["/bin/bash", "/bin/zsh"] {
        let answer = std::process::Command::new(shell)
            .args(["-c", script])
            .arg(scripts().join("remote/common.sh"))
            .arg(windows.path())
            .env("LC_ALL", "C")
            .output()
            .unwrap();
        let answer = String::from_utf8(answer.stdout).unwrap();
        assert_eq!(
            answer,
            "names;programs;1;last;SORT.EXE;cmd.exe;code\n/mnt/c/Windows\n"
        );
    }
}
