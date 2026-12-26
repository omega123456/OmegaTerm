pub mod hook_reports;

mod own_records;
mod transcripts;

pub use own_records::OwnRecords;
pub use transcripts::transcript_in;

use super::login::Login;
use super::programs::RunningProgram;
use crate::contract::agents::AgentId;

const MARKS_IN_A_CONVERSATION: [char; 4] = ['-', '_', '.', ':'];
const OPTION_PREFIX: char = '-';
const LONGEST_CONVERSATION: usize = 200;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum KnownConversation {
    NothingRecorded,
    NotUsedYet,
    Used(String),
}

#[derive(Clone, Copy, Debug)]
pub struct AgentProgram<'agent> {
    pub agent: &'agent AgentId,
    pub program: &'agent RunningProgram,
    pub login: Option<&'agent Login>,
}

pub trait ConversationSource: Send {
    fn conversation_of(&self, program: AgentProgram<'_>) -> KnownConversation;
}

pub fn is_usable(conversation: &str) -> bool {
    let is_allowed = |character: char| {
        character.is_ascii_alphanumeric() || MARKS_IN_A_CONVERSATION.contains(&character)
    };
    let has_fitting_length = (1..=LONGEST_CONVERSATION).contains(&conversation.len());
    has_fitting_length
        && !conversation.starts_with(OPTION_PREFIX)
        && conversation.chars().all(is_allowed)
}
