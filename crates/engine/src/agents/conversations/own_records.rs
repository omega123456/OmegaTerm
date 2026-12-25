use std::fs;
use std::path::Path;

use serde::Deserialize;

use super::{AgentProgram, ConversationSource, KnownConversation, is_usable};

const RECORDS_FOLDER: &str = "sessions";
const PROJECTS_FOLDER: &str = "projects";
const TRANSCRIPT_EXTENSION: &str = "jsonl";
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
        if !has_transcript(&login.folder, &record.session_id) {
            return KnownConversation::NotUsedYet;
        }
        KnownConversation::Used(record.session_id)
    }
}

fn has_transcript(login_folder: &Path, conversation: &str) -> bool {
    let file_name = format!("{conversation}.{TRANSCRIPT_EXTENSION}");
    let Ok(projects) = fs::read_dir(login_folder.join(PROJECTS_FOLDER)) else {
        return false;
    };
    projects
        .filter_map(Result::ok)
        .any(|project| project.path().join(&file_name).is_file())
}
