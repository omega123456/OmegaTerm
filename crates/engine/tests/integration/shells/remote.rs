use std::path::{Path, PathBuf};

use omegaterm_engine::contract::activity::ExitStatus;
use omegaterm_engine::contract::shells::{Platform, ShellId};
use omegaterm_engine::folders::BundledFolders;
use omegaterm_engine::shells::names::{NamesInParts, NamesPart};
use omegaterm_engine::shells::remote::connection::{
    AnnouncedShell, EndedConnection, FurtherShell, StartedConnection,
};
use omegaterm_engine::shells::remote::linux_folder::{ReportedFolder, WantedFolder, linux_folder};
use omegaterm_engine::shells::remote::questions::{
    Marker, MarkerChange, Question, ShellAnswer, ShellChoices,
};
use omegaterm_engine::shells::remote::start::{
    Announcement, Hooks, LoginShell, for_any_login_shell, start_command, start_of_ssh,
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

const NETWORK_FOLDERS: [&str; 4] = [
    r"\\host\share",
    "//host/share",
    r"\\wsl.localhost\Ubuntu\home\me",
    r"\??\UNC\host\share",
];

fn folder_reported_elsewhere(folder: &str, platform: Platform) -> Option<PathBuf> {
    let reported = ReportedFolder {
        folder: Path::new(folder),
        current_folder: Path::new("/home/me"),
        is_elsewhere: true,
    };
    reported.usable_on(platform)
}

#[test]
fn a_network_folder_reported_by_a_shell_elsewhere_is_ignored_on_windows() {
    for folder in NETWORK_FOLDERS {
        let used = folder_reported_elsewhere(folder, Platform::Windows);
        assert_eq!(used, None, "{folder}");
    }
}

#[test]
fn a_network_folder_reported_by_a_shell_on_this_computer_is_ignored_on_windows() {
    for folder in NETWORK_FOLDERS {
        let reported = ReportedFolder {
            folder: Path::new(folder),
            current_folder: Path::new(r"C:\work"),
            is_elsewhere: false,
        };
        assert_eq!(reported.usable_on(Platform::Windows), None, "{folder}");
    }
}

#[test]
fn a_folder_on_the_share_that_the_pane_is_in_is_used() {
    let folder = Path::new(r"\\wsl.localhost\Ubuntu\home\me\api");
    for is_elsewhere in [true, false] {
        let reported = ReportedFolder {
            folder,
            current_folder: Path::new(r"\\wsl.localhost\Ubuntu\home\me"),
            is_elsewhere,
        };
        let used = reported.usable_on(Platform::Windows);
        assert_eq!(used.as_deref(), Some(folder));
    }
}

#[test]
fn an_ordinary_folder_reported_by_a_shell_elsewhere_is_written_the_linux_way() {
    for platform in [Platform::Mac, Platform::Windows] {
        for folder in ["/home/me/api", r"\home\me\api"] {
            let used = folder_reported_elsewhere(folder, platform);
            assert_eq!(used, Some("/home/me/api".into()), "{folder}");
        }
    }
}

#[test]
fn a_reported_folder_that_begins_with_two_slashes_is_used_on_the_mac() {
    let used = folder_reported_elsewhere("//host/share", Platform::Mac);
    assert_eq!(used, Some("//host/share".into()));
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
    assert_eq!(
        for_any_login_shell(&command),
        format!("exec sh -c '{command}'")
    );
}

#[test]
fn only_ssh_includes_the_busybox_probe() {
    let scripts = scripts();
    let ssh = start_of_ssh(&scripts).unwrap();
    assert!(ssh.contains("busybox_login"));
    assert!(!ssh.contains(['\n', '"']));
    assert_eq!(ssh.matches('\'').count(), 2);
    let regular = start_command(&scripts, NUMBER).unwrap();
    assert!(!regular.contains("busybox_login"));
}

#[test]
fn hooks_are_typed_in_short_printable_lines_between_two_marks() {
    let scripts = scripts();
    let long_folder = PathBuf::from(format!("/home/é's/{}", "long-name/".repeat(200)));
    for login_shell in [
        LoginShell::OldBash,
        LoginShell::Bash,
        LoginShell::Zsh,
        LoginShell::Sh,
        LoginShell::BusyBox,
    ] {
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
    assert_eq!(
        files_of(&bash),
        [
            "bashrc",
            "following.sh",
            "ssh.sh",
            "switch-user.sh",
            "ssh-start"
        ]
    );
    let zsh = Hooks {
        choices: ShellChoices {
            shows_shell_prompt: true,
            runs_ssh_plainly: true,
            runs_sudo_plainly: true,
        },
        ..hooks_for(&scripts, LoginShell::Zsh)
    };
    let expected = [
        ".zshenv",
        ".zprofile",
        ".zshrc",
        "hooks.zsh",
        "following.sh",
        "ssh.sh",
        "switch-user.sh",
        "ssh-start",
        "shell-prompt",
        "plain-ssh",
        "plain-sudo",
    ];
    assert_eq!(files_of(&zsh), expected);
    let sh = hooks_for(&scripts, LoginShell::Sh);
    assert_eq!(files_of(&sh), ["shrc"]);
    for without_hooks in [LoginShell::Other, LoginShell::UnusableSh] {
        let other = hooks_for(&scripts, without_hooks);
        assert_eq!(files_of(&other), Vec::<String>::new());
    }
}

#[test]
fn the_start_command_for_a_server_is_typed_in_lines_that_belong_together() {
    let scripts = scripts();
    let lines = typed_lines(&hooks_for(&scripts, LoginShell::Bash));
    let after_name = lines
        .iter()
        .skip_while(|line| *line != "omegaterm-file ssh-start");
    let start: Vec<String> = after_name
        .skip(1)
        .take_while(|line| *line != "omegaterm-end")
        .cloned()
        .collect();
    assert!(start.len() > 1);
    assert_eq!(start.concat(), start_of_ssh(&scripts).unwrap());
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
        ("sh", LoginShell::Sh),
        ("other sh", LoginShell::UnusableSh),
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
    assert_eq!(run.typed(), b"\x0er%65cho%20%C3%A9%3B%0A%25;");
    let files = Question::ListFiles {
        number: 7,
        start_of_path: "a b/c".into(),
    };
    assert_eq!(files.typed(), b"\x0ef%37%20a%20b/c;");
    assert_eq!(Question::ReadChanges { number: 9 }.typed(), b"\x0eg%39;");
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
    assert_eq!(switched(true), b"\x0em%38%20on%20shell-prompt;");
    assert_eq!(switched(false), b"\x0em%38%20off%20shell-prompt;");
}

#[test]
fn a_question_never_reads_as_a_command_of_a_shell_that_does_not_know_it() {
    let typed = Question::RunCommand("eboot".into()).typed();
    assert_eq!(typed, b"\x0er%65boot;");
}

#[test]
fn questions_for_a_simple_shell_are_letters_and_octal_codes() {
    let run = Question::RunCommand("echo é;\n%'\\".into());
    let expected = r"recho\0040\0303\0251\0073\0012\0045\0047\0134";
    assert_eq!(run.in_octal(), expected);
}

#[test]
fn an_answer_has_the_number_of_its_question() {
    let answer = ShellAnswer::read(&message("answer", "7;a%20b;c/")).unwrap();
    assert_eq!(answer.number, 7);
    assert_eq!(answer.words, ["a b", "c/"]);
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

fn ended_with(status: i32) -> EndedConnection {
    EndedConnection {
        number: NUMBER.into(),
        status: ExitStatus(status),
    }
}

#[test]
fn another_user_is_announced_with_a_good_number_and_a_name() {
    let body = format!("{NUMBER};b%6fb");
    let announced = AnnouncedShell::of_other_user(&message("switching", &body)).unwrap();
    assert_eq!(announced.number, NUMBER);
    assert_eq!(announced.shell, FurtherShell::OfOtherUser("bob".into()));
    assert_eq!(announced.login, None);
    for bad in ["short;bob", ";bob", NUMBER] {
        let announced = AnnouncedShell::of_other_user(&message("switching", bad));
        assert_eq!(announced, None);
    }
}

#[test]
fn a_server_and_another_user_read_a_status_in_their_own_way() {
    let body = format!("{NUMBER};web1;web1.example;22;me");
    let server = AnnouncedShell::on_server(&message("connecting", &body)).unwrap();
    let user = FurtherShell::OfOtherUser("bob".into());
    let refusals = |shell: &FurtherShell| {
        let statuses = [0, 1, 2, 128, 129, 145, 255].into_iter();
        let refused =
            statuses.filter(|status| shell.may_have_refused_the_script(&ended_with(*status)));
        refused.collect::<Vec<_>>()
    };
    assert_eq!(refusals(&server.shell), [1, 2, 128]);
    assert_eq!(refusals(&user), [2, 128]);
    assert!(server.shell.was_lost(&ended_with(255)));
    assert!(!user.was_lost(&ended_with(255)));
    assert!(server.shell.expects_an_answer_after(&ended_with(1)));
    assert!(!user.expects_an_answer_after(&ended_with(1)));
}

#[test]
fn every_status_of_a_stopped_program_is_known() {
    let stopped = (0..=255).filter(|status| ended_with(*status).is_suspended());
    assert_eq!(stopped.collect::<Vec<_>>(), [145, 146, 147, 148]);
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
    let empty = TempDir::new().unwrap();
    for file in ["cmd.exe", "SORT.EXE", "code", "library.dll", "code.cmd"] {
        std::fs::write(windows.path().join(file), "").unwrap();
    }
    let script = "omegaterm_tell() { echo \"$1\"; }
        . \"$0\"
        omegaterm_begin_list programs
        omegaterm_add_windows_programs \"$1\"
        [ -n \"${ZSH_VERSION-}\" ] || omegaterm_add_windows_programs \"$2\"
        omegaterm_end_list
        for folder in /mnt/c/Windows /mnt/data/bin /usr/bin; do
            omegaterm_is_on_windows_drive $folder && echo $folder
        done";
    for shell in ["/bin/bash", "/bin/zsh", "/bin/dash"] {
        let answer = std::process::Command::new(shell)
            .args(["-c", script])
            .arg(scripts().join("remote/common.sh"))
            .arg(windows.path())
            .arg(empty.path())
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
