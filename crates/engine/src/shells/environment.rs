use std::env;

use portable_pty::CommandBuilder;

use super::adapter::ShellSetup;
use super::posix_paths::path_for_fish;

pub const SECRET_VARIABLE: &str = "OMEGATERM_SECRET";
pub const FOLDER_VARIABLE: &str = "OMEGATERM_FOLDER";
const TERMINAL_TYPE: &str = "xterm-256color";
const FULL_COLOUR: &str = "truecolor";
const PROGRAM_NAME: &str = "omegaTerm";
const USUAL_LANGUAGE: &str = "en_US.UTF-8";
const LANGUAGE_VARIABLES: [&str; 3] = ["LC_ALL", "LC_CTYPE", "LANG"];
const VARIABLES_OF_OTHER_TERMINALS: [&str; 4] = [
    "TERM_SESSION_ID",
    "ITERM_SESSION_ID",
    "ITERM_PROFILE",
    "WT_SESSION",
];

pub fn shell_command(setup: &ShellSetup) -> CommandBuilder {
    let mut command = CommandBuilder::new(&setup.shell.program);
    command.cwd(&setup.folder);
    describe_terminal(&mut command);
    #[cfg(unix)]
    {
        command.env("HOME", &setup.home);
        command.env("SHELL", &setup.shell.program);
    }
    command
}

pub fn give_secret(command: &mut CommandBuilder, setup: &ShellSetup) {
    command.env(SECRET_VARIABLE, &setup.secret);
    command.env(FOLDER_VARIABLE, &setup.messages);
}

pub fn describe_terminal(command: &mut CommandBuilder) {
    for variable in VARIABLES_OF_OTHER_TERMINALS {
        command.env_remove(variable);
    }
    command.env("TERM", TERMINAL_TYPE);
    command.env("COLORTERM", FULL_COLOUR);
    command.env("TERM_PROGRAM", PROGRAM_NAME);
    command.env("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION"));
    let has_language = LANGUAGE_VARIABLES
        .iter()
        .any(|variable| env::var_os(variable).is_some_and(|value| !value.is_empty()));
    if !has_language {
        command.env("LANG", USUAL_LANGUAGE);
    }
}

pub fn folder_for_fish(setup: &ShellSetup) -> String {
    path_for_fish(&setup.messages)
}
