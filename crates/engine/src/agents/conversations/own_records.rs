use std::fs;
use std::path::Path;

use serde::Deserialize;

use super::{AgentProgram, ConversationSource, KnownConversation, is_usable, transcript_in};

const RECORDS_FOLDER: &str = "sessions";
const PROJECTS_FOLDER: &str = "projects";
const MILLISECONDS_IN_A_SECOND: u64 = 1000;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProgramRecord {
    pid: u32,
    session_id: String,
    started_at: u64,
}

impl ProgramRecord {
    fn read(file: &Path) -> Option<Self> {
        let text = fs::read_to_string(file).ok()?;
        serde_json::from_str(&text).ok()
    }

    fn is_about(&self, program: &AgentProgram<'_>) -> bool {
        let recorded_second = self.started_at / MILLISECONDS_IN_A_SECOND;
        self.pid == program.program.id && recorded_second >= program.program.started
    }
}

#[derive(Debug, Default)]
pub struct OwnRecords;

impl ConversationSource for OwnRecords {
    fn conversation_of(&self, program: AgentProgram<'_>) -> KnownConversation {
        let Some(login) = program.login else {
            return KnownConversation::NothingRecorded;
        };
        let file_name = format!("{}.json", program.program.id);
        let record = ProgramRecord::read(&login.folder.join(RECORDS_FOLDER).join(file_name))
            .filter(|record| record.is_about(&program) && is_usable(&record.session_id));
        let Some(record) = record else {
            return KnownConversation::NothingRecorded;
        };
        let transcripts = login.folder.join(PROJECTS_FOLDER);
        if transcript_in(&transcripts, &record.session_id).is_none() {
            return KnownConversation::NotUsedYet;
        }
        KnownConversation::Used(record.session_id)
    }
}
