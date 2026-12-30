use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::questions::{ShellChoices, octal_code};
use crate::command_line::fish_files::write_private;
use crate::shells::adapter::ShellSetup;
use crate::shells::environment::terminal_description;
use crate::shells::names::quoted_for_posix;
use crate::shells::secret::is_secret;
use crate::terminal::messages::Message;

const REMOTE_SCRIPTS: &str = "remote";
const START_SCRIPT: &str = "start.sh";
const BUSYBOX_START: &str = "busybox-start.sh";
const NORMAL_TOOLS: &str = "normal_tools || give_up";
const RECEIVING_SCRIPT: &str = "receive.sh";
const ESCAPE_PLACE: &str = "ESCAPE";
const BELL_PLACE: &str = "BELL";
const NUMBER_PLACE: &str = "NUMBER";
const FUNCTIONS: [&str; 3] = ["following.sh", "ssh.sh", "switch-user.sh"];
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
const START_BYTES_IN_A_LINE: usize = 500;

const FILES_OF_BASH: &[TypedFile] = &[TypedFile {
    name: "bashrc",
    scripts: &["remote/common.sh", "hooks.bash", "remote/answers.bash"],
}];
const FILES_OF_SH: &[TypedFile] = &[TypedFile {
    name: "shrc",
    scripts: &["remote/common.sh", "remote/hooks.sh"],
}];
const FILES_OF_BUSYBOX: &[TypedFile] = &[TypedFile {
    name: "shrc",
    scripts: &["remote/busybox.sh", "remote/common.sh", "remote/hooks.sh"],
}];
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
    Sh,
    BusyBox,
    UnusableSh,
    Other,
}

impl LoginShell {
    fn from_name(name: &str) -> Self {
        match name {
            "old bash" => Self::OldBash,
            "bash" => Self::Bash,
            "zsh" => Self::Zsh,
            "sh" => Self::Sh,
            "busybox" => Self::BusyBox,
            "other sh" => Self::UnusableSh,
            _ => Self::Other,
        }
    }

    const fn files(self) -> &'static [TypedFile] {
        match self {
            Self::OldBash | Self::Bash => FILES_OF_BASH,
            Self::Zsh => FILES_OF_ZSH,
            Self::Sh => FILES_OF_SH,
            Self::BusyBox => FILES_OF_BUSYBOX,
            Self::UnusableSh | Self::Other => &[],
        }
    }

    pub const fn has_hooks(self) -> bool {
        !matches!(self, Self::UnusableSh | Self::Other)
    }

    const fn follows_the_person(self) -> bool {
        matches!(self, Self::OldBash | Self::Bash | Self::Zsh)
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
    let remote = scripts.join(REMOTE_SCRIPTS);
    let start = fs::read_to_string(remote.join(START_SCRIPT))?;
    let probe = fs::read_to_string(remote.join(BUSYBOX_START))?;
    let ssh_start = start.replace(NORMAL_TOOLS, probe.trim_end());
    Ok(for_any_login_shell(&in_one_line(&ssh_start)))
}

pub fn give_start_of_ssh(setup: &ShellSetup) -> io::Result<()> {
    let start = format!("{}\n", start_of_ssh(&setup.scripts)?);
    write_private(&setup.messages.join(SSH_START_FILE), &start)
}

pub fn give_functions(setup: &ShellSetup) -> io::Result<()> {
    for functions in FUNCTIONS {
        let text = fs::read_to_string(setup.scripts.join(functions))?;
        write_private(&setup.messages.join(functions), &text)?;
    }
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
        if self.login_shell.follows_the_person() {
            self.add_functions(&mut lines)?;
        }
        if self.login_shell.has_hooks() {
            self.add_markers(&mut lines);
        }
        lines.push(END_MARK.into());
        Ok((lines.join(ENTER) + ENTER).into_bytes())
    }

    fn add_functions(&self, lines: &mut Vec<String>) -> io::Result<()> {
        for functions in FUNCTIONS {
            lines.push(format!("{FILE_MARK} {functions}"));
            self.add_script(lines, functions)?;
        }
        self.add_start_of_ssh(lines)
    }

    fn add_markers(&self, lines: &mut Vec<String>) {
        let markers = self.choices.markers().into_iter();
        let switched_on = markers.filter(|marker| marker.is_on);
        lines.extend(switched_on.map(|marker| format!("{FILE_MARK} {}", marker.name)));
    }

    fn add_start_of_ssh(&self, lines: &mut Vec<String>) -> io::Result<()> {
        let start = start_of_ssh(self.scripts)?;
        let parts = start.as_bytes().chunks(START_BYTES_IN_A_LINE);
        lines.push(format!("{FILE_MARK} {SSH_START_FILE}"));
        lines.extend(parts.map(|part| String::from_utf8_lossy(part).into_owned()));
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
    bytes.iter().copied().map(octal_code).collect()
}
