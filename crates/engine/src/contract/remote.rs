use std::fmt;
use std::path::PathBuf;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct ServerName(String);

impl ServerName {
    pub fn new(name: &str) -> Self {
        Self(without_control_characters(name))
    }
}

impl fmt::Display for ServerName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct ShownFolder(String);

impl ShownFolder {
    pub fn new(folder: &str) -> Self {
        Self(without_control_characters(folder))
    }
}

impl fmt::Display for ShownFolder {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepeatableLogin {
    pub server: ServerName,
    pub command: String,
    pub folder: Option<PathBuf>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ServerSplit {
    Repeats(RepeatableLogin),
    NotRepeatable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LoginNotice {
    Connecting(ServerName),
    Failed(ServerName),
    Lost(ServerName),
    FolderNotFound {
        server: ServerName,
        folder: ShownFolder,
    },
}

fn without_control_characters(text: &str) -> String {
    text.chars()
        .filter(|character| !character.is_control())
        .collect()
}
