use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::questions::ShellChoices;
use crate::command_line::fish_files::write_private;
use crate::shells::adapter::ShellSetup;
use crate::shells::environment::terminal_description;
use crate::shells::names::quoted_for_posix;
use crate::shells::secret::is_secret;
use crate::terminal::messages::Message;

const REMOTE_SCRIPTS: &str = "remote";
const START_SCRIPT: &str = "start.sh";
const RECEIVING_SCRIPT: &str = "receive.sh";
const ESCAPE_PLACE: &str = "ESCAPE";
const BELL_PLACE: &str = "BELL";
const NUMBER_PLACE: &str = "NUMBER";
const SSH_FUNCTION: &str = "ssh.sh";
const SSH_START_FILE: &str = "ssh-start";
const COMMAND_SEPARATOR: &str = ";";
const ENDINGS_THAT_GO_ON: [&str; 5] = ["{", ";;", " do", " then", " in"];

const BEGIN_MARK: &str = "omegaterm-begin";
const PROGRAM_END_MARK: &str = "omegaterm-program";
const FILE_MARK: &str = "omegaterm-file";
const END_MARK: &str = "omegaterm-end";
const WANTED_FOLDER_VARIABLE: &str = "wanted_folder";
const ENTER: &str = "\r";
const FOLDER_BYTES_IN_A_LINE: usize = 100;

const FILE_WITH_SSH_FUNCTION: TypedFile = TypedFile {
    name: SSH_FUNCTION,
    scripts: &[SSH_FUNCTION],
};
const FILES_OF_BASH: &[TypedFile] = &[
    TypedFile {
        name: "bashrc",
        scripts: &["hooks.bash", "remote/common.sh", "remote/answers.bash"],
    },
    FILE_WITH_SSH_FUNCTION,
];
const FILES_OF_ZSH: &[TypedFile] = &[
    TypedFile {
        name: ".zshenv",
        scripts: &["zshenv"],
    },
    TypedFile {
        name: ".zprofile",
        scripts: &["zprofile"],
    },
    TypedFile {
        name: ".zshrc",
        scripts: &["zshrc"],
    },
    TypedFile {
        name: "hooks.zsh",
        scripts: &["hooks.zsh", "remote/common.sh", "remote/answers.zsh"],
    },
    FILE_WITH_SSH_FUNCTION,
];

struct TypedFile {
    name: &'static str,
    scripts: &'static [&'static str],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoginShell {
    OldBash,
    Bash,
    Zsh,
    Other,
}

impl LoginShell {
    fn from_name(name: &str) -> Self {
        match name {
            "old bash" => Self::OldBash,
            "bash" => Self::Bash,
            "zsh" => Self::Zsh,
            _ => Self::Other,
        }
    }

    const fn files(self) -> &'static [TypedFile] {
        match self {
            Self::OldBash | Self::Bash => FILES_OF_BASH,
            Self::Zsh => FILES_OF_ZSH,
            Self::Other => &[],
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Announcement {
    pub secret: String,
    pub login_shell: LoginShell,
    pub user: String,
    pub home: PathBuf,
}

impl Announcement {
    pub fn read(message: &Message) -> Option<Self> {
        let mut values = message.values().into_iter();
        Some(Self {
            secret: values.next().filter(|secret| is_secret(secret))?,
            login_shell: LoginShell::from_name(&values.next()?),
            user: values.next()?,
            home: values.next()?.into(),
        })
    }
}

pub fn start_command(scripts: &Path, one_time_number: &str) -> io::Result<String> {
    Ok(start_command_with_places(scripts)?
        .replace(ESCAPE_PLACE, "\x1b")
        .replace(BELL_PLACE, "\x07")
        .replace(NUMBER_PLACE, one_time_number))
}

fn start_command_with_places(scripts: &Path) -> io::Result<String> {
    let script = fs::read_to_string(scripts.join(REMOTE_SCRIPTS).join(START_SCRIPT))?;
    Ok(in_one_line(&script))
}

pub fn start_of_ssh(scripts: &Path) -> io::Result<String> {
    Ok(for_any_login_shell(&start_command_with_places(scripts)?))
}

pub fn give_start_of_ssh(setup: &ShellSetup) -> io::Result<()> {
    let start = format!("{}\n", start_of_ssh(&setup.scripts)?);
    write_private(&setup.messages.join(SSH_START_FILE), &start)
}

pub fn give_ssh_function(setup: &ShellSetup) -> io::Result<()> {
    let function = fs::read_to_string(setup.scripts.join(SSH_FUNCTION))?;
    write_private(&setup.messages.join(SSH_FUNCTION), &function)?;
    give_start_of_ssh(setup)
}

pub fn for_any_login_shell(start_command: &str) -> String {
    format!("exec sh -c '{start_command}'")
}

fn in_one_line(script: &str) -> String {
    let mut whole = String::new();
    for line in script.lines().map(str::trim) {
        whole.push_str(line);
        whole.push_str(separator_after(line));
    }
    whole.trim_end_matches(COMMAND_SEPARATOR).into()
}

fn separator_after(line: &str) -> &'static str {
    let is_choice = line.ends_with(')') && !line.contains('(');
    let goes_on = ENDINGS_THAT_GO_ON
        .iter()
        .any(|ending| line.ends_with(ending));
    if line.is_empty() {
        return "";
    }
    if is_choice || goes_on {
        return " ";
    }
    COMMAND_SEPARATOR
}

#[derive(Clone, Copy, Debug)]
pub struct Hooks<'session> {
    pub scripts: &'session Path,
    pub login_shell: LoginShell,
    pub folder: Option<&'session Path>,
    pub choices: ShellChoices,
}

impl Hooks<'_> {
    pub fn typed(&self) -> io::Result<Vec<u8>> {
        let mut lines = vec![BEGIN_MARK.into(), exported_terminal_description()];
        lines.extend(self.lines_with_folder());
        self.add_script(&mut lines, &format!("{REMOTE_SCRIPTS}/{RECEIVING_SCRIPT}"))?;
        lines.push(PROGRAM_END_MARK.into());
        for file in self.login_shell.files() {
            self.add_file(&mut lines, file)?;
        }
        if self.login_shell != LoginShell::Other {
            self.add_generated_files(&mut lines)?;
        }
        lines.push(END_MARK.into());
        Ok((lines.join(ENTER) + ENTER).into_bytes())
    }

    fn add_generated_files(&self, lines: &mut Vec<String>) -> io::Result<()> {
        lines.push(format!("{FILE_MARK} {SSH_START_FILE}"));
        lines.push(start_of_ssh(self.scripts)?);
        let markers = self.choices.markers().into_iter();
        let switched_on = markers.filter(|marker| marker.is_on);
        lines.extend(switched_on.map(|marker| format!("{FILE_MARK} {}", marker.name)));
        Ok(())
    }

    fn add_file(&self, lines: &mut Vec<String>, file: &TypedFile) -> io::Result<()> {
        lines.push(format!("{FILE_MARK} {}", file.name));
        file.scripts
            .iter()
            .try_for_each(|script| self.add_script(lines, script))
    }

    fn add_script(&self, lines: &mut Vec<String>, script: &str) -> io::Result<()> {
        let text = fs::read_to_string(self.scripts.join(script))?;
        lines.extend(text.lines().map(Into::into));
        Ok(())
    }

    fn lines_with_folder(&self) -> Vec<String> {
        let folder = self.folder.map(Path::to_string_lossy).unwrap_or_default();
        let mut lines = vec![format!("{WANTED_FOLDER_VARIABLE}=")];
        for part in folder.as_bytes().chunks(FOLDER_BYTES_IN_A_LINE) {
            let quoted = quoted_for_posix(&as_octal(part));
            lines.push(format!(
                "{WANTED_FOLDER_VARIABLE}=${WANTED_FOLDER_VARIABLE}{quoted}"
            ));
        }
        lines
    }
}

fn exported_terminal_description() -> String {
    let variables = terminal_description().map(|variable| {
        let value = quoted_for_posix(variable.value);
        format!("{}={value}", variable.name)
    });
    format!("export {}", variables.join(" "))
}

fn as_octal(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("\\0{byte:03o}")).collect()
}
