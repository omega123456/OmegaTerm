use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{AgentProgram, ConversationSource, KnownConversation, is_usable};
use crate::contract::agents::AgentId;
use crate::settings::replace_file::replace_file;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ConversationReport {
    pub agent: AgentId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<PathBuf>,
    pub program: u32,
    pub program_started: u64,
}

#[derive(Clone, Debug)]
pub struct HookReports {
    folder: PathBuf,
}

impl HookReports {
    pub const fn in_folder(folder: PathBuf) -> Self {
        Self { folder }
    }

    pub fn keep(&self, report: &ConversationReport) -> io::Result<()> {
        let text = toml_edit::ser::to_string(report).map_err(io::Error::other)?;
        replace_file(&self.file_of(report.program), &text)
    }

    pub fn report_of(&self, program: &AgentProgram<'_>) -> Option<ConversationReport> {
        ConversationReport::read(&self.file_of(program.program.id))
            .filter(|report| report.is_about(program))
    }

    pub(in crate::agents) fn still_reports_folder(&self, earlier: &ConversationReport) -> bool {
        ConversationReport::read(&self.file_of(earlier.program))
            .is_some_and(|report| report.has_same_folder_as(earlier))
    }

    fn file_of(&self, program: u32) -> PathBuf {
        self.folder.join(format!("{program}.toml"))
    }
}

impl ConversationReport {
    fn read(file: &Path) -> Option<Self> {
        let text = fs::read_to_string(file).ok()?;
        toml_edit::de::from_str(&text).ok()
    }

    pub(in crate::agents) fn has_same_folder_as(&self, earlier: &Self) -> bool {
        let same_process =
            self.program == earlier.program && self.program_started == earlier.program_started;
        let same_agent = self.agent == earlier.agent;
        same_process && same_agent && self.folder == earlier.folder
    }

    fn is_about(&self, program: &AgentProgram<'_>) -> bool {
        self.agent == *program.agent
            && self.program == program.program.id
            && self.program_started == program.program.started
    }
}

impl ConversationSource for HookReports {
    fn conversation_of(&self, program: AgentProgram<'_>) -> KnownConversation {
        self.report_of(&program)
            .map_or(KnownConversation::NothingRecorded, |report| {
                let conversation = report.conversation;
                conversation
                    .filter(|conversation| is_usable(conversation))
                    .map_or(KnownConversation::NotUsedYet, KnownConversation::Used)
            })
    }
}
