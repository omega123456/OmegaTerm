use std::fmt::Write;

use crate::terminal::messages::Message;

pub const SHELL_PROMPT_MARKER: &str = "shell-prompt";
const QUESTION_KEY: char = '\x0e';
const QUESTION_END: char = ';';
const CHARACTERS_TYPED_AS_THEY_ARE: &[u8] = b"_./-";

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Question {
    RunCommand(String),
    ListFiles { number: u64, start_of_path: String },
    SwitchMarker(MarkerChange),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarkerChange {
    pub number: u64,
    pub marker: &'static str,
    pub is_on: bool,
}

impl MarkerChange {
    const fn direction(&self) -> &'static str {
        if self.is_on {
            return "on";
        }
        "off"
    }
}

impl Question {
    pub fn typed(&self) -> Vec<u8> {
        let kind = self.kind();
        let text = encoded(&self.text());
        format!("{QUESTION_KEY}{kind}{text}{QUESTION_END}").into_bytes()
    }

    const fn kind(&self) -> char {
        match self {
            Self::RunCommand(_) => 'r',
            Self::ListFiles { .. } => 'f',
            Self::SwitchMarker(_) => 'm',
        }
    }

    fn text(&self) -> String {
        match self {
            Self::RunCommand(command) => command.clone(),
            Self::ListFiles {
                number,
                start_of_path,
            } => format!("{number} {start_of_path}"),
            Self::SwitchMarker(change) => {
                format!("{} {} {}", change.number, change.direction(), change.marker)
            }
        }
    }
}

fn encoded(text: &str) -> String {
    text.bytes().fold(String::new(), |mut encoded, byte| {
        let is_plain = byte.is_ascii_alphanumeric() || CHARACTERS_TYPED_AS_THEY_ARE.contains(&byte);
        if is_plain {
            encoded.push(char::from(byte));
            return encoded;
        }
        let _ = write!(encoded, "%{byte:02X}");
        encoded
    })
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShellAnswer {
    pub number: u64,
    pub files: Vec<String>,
}

impl ShellAnswer {
    pub fn read(message: &Message) -> Option<Self> {
        let mut values = message.values().into_iter();
        Some(Self {
            number: values.next()?.parse().ok()?,
            files: values.collect(),
        })
    }
}
