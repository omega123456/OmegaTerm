use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use omegaterm_engine::contract::shells::{ShellDescription, ShellId};
use omegaterm_engine::folders::BundledFolders;
use omegaterm_engine::shells::adapter::{
    CommandPainter, CompletionSource, ShellCommand, ShellSetup, adapter_for,
};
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
    let command = adapter_for(setup_for(shell, &scripts())).launch().unwrap();
    let arguments = command.get_argv().iter().skip(1);
    arguments
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect()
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
    let secret = fs::read_to_string(messages.path().join("secret")).unwrap();
    assert_eq!(secret, "s3cret\n");
    let hooks = command.get_argv()[2].to_string_lossy();
    assert!(hooks.ends_with("hooks.bash"));
}

#[test]
fn bash_gets_control_characters_as_text() {
    let mut bash = adapter_for(setup_for(ShellId::Bash, &scripts()));
    let typed = bash.submit(&command_of("a\n\tb")).unwrap();
    assert_eq!(typed, b"\x15a\x16\n\x16\tb\r");
    assert_eq!(bash.painter(), CommandPainter::Engine);
}

#[test]
fn plain_terminals_start_without_hooks() {
    assert_eq!(arguments_of(ShellId::Fish), ["--login", "-i"]);
    assert_eq!(arguments_of(ShellId::GitBash), ["--login", "-i"]);
    assert_eq!(
        arguments_of(ShellId::Wsl("Ubuntu".into())),
        ["--distribution", "Ubuntu", "--cd", "/start"]
    );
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
fn cmd_reports_its_folder_through_the_prompt() {
    let mut cmd = adapter_for(setup_for(ShellId::Cmd, &scripts()));
    let command = cmd.launch().unwrap();
    let prompt = command.get_env("PROMPT").unwrap().to_string_lossy();
    assert_eq!(prompt, "$P$G$E]9278;s3cret;prompt;$P\x07");
    assert_eq!(cmd.completions(), CompletionSource::Files);
    assert_eq!(cmd.clear_screen_command(), Some("cls"));
    assert_eq!(cmd.change_folder(Path::new("/a b")), "cd /d \"/a b\"");
}
