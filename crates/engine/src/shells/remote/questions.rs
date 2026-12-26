use super::connection::AfterConnection;
use crate::terminal::messages::Message;

const SHELL_PROMPT_MARKER: &str = "shell-prompt";
const PLAIN_SSH_MARKER: &str = "plain-ssh";
const PLAIN_SUDO_MARKER: &str = "plain-sudo";
const NUMBER_OF_MARKERS: usize = 3;
const CONNECT_AGAIN: &str = "omegaterm-again\r";
const NOTHING_MORE: &str = "omegaterm-done\r";
const QUESTION_KEY: char = '\x0e';
const QUESTION_END: char = ';';
const CHARACTERS_TYPED_AS_THEY_ARE: &[u8] = b"_./-";

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ShellChoices {
    pub shows_shell_prompt: bool,
    pub runs_ssh_plainly: bool,
    pub runs_sudo_plainly: bool,
}

pub type Markers = [Marker; NUMBER_OF_MARKERS];

impl ShellChoices {
    pub const fn markers(self) -> Markers {
        [
            Marker {
                name: SHELL_PROMPT_MARKER,
                is_on: self.shows_shell_prompt,
            },
            Marker {
                name: PLAIN_SSH_MARKER,
                is_on: self.runs_ssh_plainly,
            },
            Marker {
                name: PLAIN_SUDO_MARKER,
                is_on: self.runs_sudo_plainly,
            },
        ]
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Marker {
    pub name: &'static str,
    pub is_on: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Question {
    RunCommand(String),
    ListFiles { number: u64, start_of_path: String },
    SwitchMarker(MarkerChange),
    ReadChanges { number: u64 },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarkerChange {
    pub number: u64,
    pub marker: Marker,
}

impl MarkerChange {
    const fn direction(&self) -> &'static str {
        if self.marker.is_on {
            return "on";
        }
        "off"
    }
}

impl Question {
    pub fn typed(&self) -> Vec<u8> {
        let kind = self.kind();
        let text = self.text();
        let mut bytes = text.bytes();
        let first_byte = bytes.next().map(percent_code).unwrap_or_default();
        let rest = encoded(bytes, percent_code);
        format!("{QUESTION_KEY}{kind}{first_byte}{rest}{QUESTION_END}").into_bytes()
    }

    pub fn in_octal(&self) -> String {
        let text = encoded(self.text().bytes(), octal_code);
        format!("{}{text}", self.kind())
    }

    const fn kind(&self) -> char {
        match self {
            Self::RunCommand(_) => 'r',
            Self::ListFiles { .. } => 'f',
            Self::SwitchMarker(_) => 'm',
            Self::ReadChanges { .. } => 'g',
        }
    }

    fn text(&self) -> String {
        match self {
            Self::RunCommand(command) => command.clone(),
            Self::ListFiles {
                number,
                start_of_path,
            } => format!("{number} {start_of_path}"),
            Self::ReadChanges { number } => number.to_string(),
            Self::SwitchMarker(change) => {
                format!(
                    "{} {} {}",
                    change.number,
                    change.direction(),
                    change.marker.name
                )
            }
        }
    }
}

fn encoded(bytes: impl Iterator<Item = u8>, code_of: fn(u8) -> String) -> String {
    bytes.fold(String::new(), |mut encoded, byte| {
        let is_plain = byte.is_ascii_alphanumeric() || CHARACTERS_TYPED_AS_THEY_ARE.contains(&byte);
        if is_plain {
            encoded.push(char::from(byte));
            return encoded;
        }
        encoded.push_str(&code_of(byte));
        encoded
    })
}

fn percent_code(byte: u8) -> String {
    format!("%{byte:02X}")
}

pub fn octal_code(byte: u8) -> String {
    format!("\\0{byte:03o}")
}

pub fn answer_after_connection(after: &AfterConnection) -> Vec<u8> {
    if after.connects_again {
        return CONNECT_AGAIN.into();
    }
    if after.ended.may_be_a_refused_script() {
        return NOTHING_MORE.into();
    }
    Vec::new()
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShellAnswer {
    pub number: u64,
    pub words: Vec<String>,
}

impl ShellAnswer {
    pub fn read(message: &Message) -> Option<Self> {
        let mut values = message.values().into_iter();
        Some(Self {
            number: values.next()?.parse().ok()?,
            words: values.collect(),
        })
    }
}
