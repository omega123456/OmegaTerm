use std::env;
use std::io;

use portable_pty::CommandBuilder;

use super::adapter::ShellSetup;
use crate::agents::hooks::reporter::REPORTS_VARIABLE;
use crate::command_line::fish_files::write_private;

pub const SECRET_VARIABLE: &str = "OMEGATERM_SECRET";
pub const FOLDER_VARIABLE: &str = "OMEGATERM_FOLDER";
const SECRET_FILE: &str = "secret";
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

#[cfg(unix)]
const ACCOUNT_VARIABLE: &str = "USER";
#[cfg(windows)]
const ACCOUNT_VARIABLE: &str = "USERNAME";

pub fn account_name() -> String {
    env::var(ACCOUNT_VARIABLE).unwrap_or_default()
}

#[derive(Clone, Copy, Debug)]
pub struct DescribingVariable {
    pub name: &'static str,
    pub value: &'static str,
}

pub const fn terminal_description() -> [DescribingVariable; 4] {
    [
        DescribingVariable {
            name: "TERM",
            value: TERMINAL_TYPE,
        },
        DescribingVariable {
            name: "COLORTERM",
            value: FULL_COLOUR,
        },
        DescribingVariable {
            name: "TERM_PROGRAM",
            value: PROGRAM_NAME,
        },
        DescribingVariable {
            name: "TERM_PROGRAM_VERSION",
            value: env!("CARGO_PKG_VERSION"),
        },
    ]
}

pub fn shell_command(setup: &ShellSetup) -> CommandBuilder {
    let mut command = CommandBuilder::new(&setup.shell.program);
    command.cwd(&setup.folder);
    describe_terminal(&mut command);
    describe_home(&mut command, setup);
    command.env(REPORTS_VARIABLE, &setup.conversations);
    command
}

#[cfg(unix)]
fn describe_home(command: &mut CommandBuilder, setup: &ShellSetup) {
    command.env("HOME", &setup.home);
    command.env("SHELL", &setup.shell.program);
}

#[cfg(windows)]
fn describe_home(command: &mut CommandBuilder, setup: &ShellSetup) {
    command.env("USERPROFILE", &setup.home);
}

pub fn give_secret(command: &mut CommandBuilder, setup: &ShellSetup) {
    command.env(SECRET_VARIABLE, &setup.secret);
    command.env(FOLDER_VARIABLE, &setup.messages);
}

pub fn give_secret_in_file(command: &mut CommandBuilder, setup: &ShellSetup) -> io::Result<()> {
    write_secret(setup)?;
    command.env(FOLDER_VARIABLE, &setup.messages);
    Ok(())
}

pub fn write_secret(setup: &ShellSetup) -> io::Result<()> {
    let secret = format!("{}\n", setup.secret);
    write_private(&setup.messages.join(SECRET_FILE), &secret)
}

pub fn describe_terminal(command: &mut CommandBuilder) {
    for variable in VARIABLES_OF_OTHER_TERMINALS {
        command.env_remove(variable);
    }
    for variable in terminal_description() {
        command.env(variable.name, variable.value);
    }
    let has_language = LANGUAGE_VARIABLES
        .iter()
        .any(|variable| env::var_os(variable).is_some_and(|value| !value.is_empty()));
    if !has_language {
        command.env("LANG", USUAL_LANGUAGE);
    }
}
