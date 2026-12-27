use std::env;
use std::ffi::OsString;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process;

use serde_json::Value;

pub use super::claude::ClaudeSession;
use super::rules::{FolderReport, HookRules};
use crate::agents::catalogue::Catalogue;
use crate::agents::conversations::hook_reports::{ConversationReport, HookReports};
use crate::agents::conversations::is_usable;
use crate::agents::programs::{RunningProgram, programs_above};
use crate::contract::agents::AgentId;
use crate::folders::{BundledFolders, PersonalFolders};

pub const REPORT_WORD: &str = "report-conversation";
pub const REPORTS_VARIABLE: &str = "OMEGATERM_CONVERSATIONS";
const EMPTY_ANSWER: &str = "{}\n";
const NO_ANSWER: &str = "";
const NAME_SEPARATOR: char = '.';
const LONGEST_INPUT: u64 = 16 * 1024 * 1024;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReportCall {
    agent: AgentId,
    conversation: Option<String>,
    folder: Option<PathBuf>,
}

pub struct ReportScene<'call> {
    pub rules: &'call HookRules,
    pub catalogue: &'call Catalogue,
    pub programs_above: &'call [RunningProgram],
    pub input: &'call mut dyn Read,
    pub claude: Option<ClaudeSession>,
}

struct ReportDetails {
    conversation: Option<String>,
    folder: Option<PathBuf>,
}

enum NamedConversation {
    Unknown,
    NotUsedYet,
    Used(String),
}

impl ReportCall {
    pub fn from_arguments(mut arguments: impl Iterator<Item = OsString>) -> Option<Self> {
        arguments.next().filter(|word| word == REPORT_WORD)?;
        let agent = AgentId(arguments.next()?.into_string().ok()?);
        let conversation = arguments
            .next()
            .map(|text| text.to_string_lossy().into_owned());
        let folder = arguments.next().map(PathBuf::from);
        Some(Self {
            agent,
            conversation,
            folder,
        })
    }

    pub fn carry_out(&self) -> &'static str {
        let catalogue = BundledFolders::of_current_program()
            .and_then(|bundled| Catalogue::load(&bundled.agents()).ok());
        let Some(catalogue) = catalogue else {
            return NO_ANSWER;
        };
        let Some(rules) = catalogue.hook_rules(&self.agent) else {
            return NO_ANSWER;
        };
        if let Some(reports) = reports_folder(rules).filter(|folder| folder.is_dir()) {
            let report = self.report(ReportScene {
                rules,
                catalogue: &catalogue,
                programs_above: &programs_above(process::id()),
                input: &mut io::stdin().lock(),
                claude: ClaudeSession::from_environment(|name| env::var(name).ok()),
            });
            let _ = report.map(|report| HookReports::in_folder(reports).keep(&report));
        }
        if rules.answers_with_json {
            return EMPTY_ANSWER;
        }
        NO_ANSWER
    }

    pub fn report(&self, scene: ReportScene<'_>) -> Option<ConversationReport> {
        let program = scene.programs_above.iter().find(|program| {
            let agent = scene.catalogue.agent_running_as(program);
            agent.is_some_and(|agent| agent.id == self.agent)
        })?;
        let details = self.details(scene, program.id)?;
        Some(ConversationReport {
            agent: self.agent.clone(),
            conversation: details.conversation,
            folder: details.folder,
            program: program.id,
            program_started: program.started,
        })
    }

    fn details(&self, scene: ReportScene<'_>, program: u32) -> Option<ReportDetails> {
        if scene.rules.folder_report == Some(FolderReport::Claude) {
            let input = scene.input.take(LONGEST_INPUT);
            let folder = scene.claude?.folder_for(program, input)?;
            return valid_folder(&folder).then_some(ReportDetails {
                conversation: None,
                folder: Some(folder),
            });
        }
        let conversation = match self.named_conversation(scene.rules, scene.input) {
            NamedConversation::Unknown => return None,
            NamedConversation::NotUsedYet => None,
            NamedConversation::Used(conversation) => Some(conversation),
        };
        let from_argument = scene.rules.folder_report == Some(FolderReport::Argument);
        let folder = self
            .folder
            .clone()
            .filter(|folder| from_argument && valid_folder(folder));
        Some(ReportDetails {
            conversation,
            folder,
        })
    }

    fn named_conversation(&self, rules: &HookRules, input: &mut dyn Read) -> NamedConversation {
        let found = self
            .conversation
            .clone()
            .or_else(|| conversation_in(rules, input));
        match found {
            Some(conversation) if conversation.is_empty() => NamedConversation::NotUsedYet,
            Some(conversation) if is_usable(&conversation) => NamedConversation::Used(conversation),
            Some(_) | None => NamedConversation::Unknown,
        }
    }
}

fn valid_folder(folder: &Path) -> bool {
    folder.is_absolute() && has_no_control_characters(folder)
}

fn has_no_control_characters(folder: &Path) -> bool {
    folder
        .to_str()
        .is_some_and(|folder| !folder.chars().any(char::is_control))
}

fn reports_folder(rules: &HookRules) -> Option<PathBuf> {
    let named = env::var_os(REPORTS_VARIABLE).map(PathBuf::from);
    if !rules.drops_variables {
        return named;
    }
    named.or_else(|| {
        let program = env::current_exe().ok()?;
        let folders = PersonalFolders::for_program(&program, &env::home_dir()?);
        Some(folders.conversations())
    })
}

fn conversation_in(rules: &HookRules, input: &mut dyn Read) -> Option<String> {
    let mut text = Vec::new();
    input.take(LONGEST_INPUT).read_to_end(&mut text).ok()?;
    let payload: Value = serde_json::from_slice(&text).ok()?;
    let has_text = |name: &String| text_at(&payload, name).is_some();
    let lacks_something = !rules.required.iter().all(has_text);
    let is_about_another_agent = rules.not_with.iter().any(has_text);
    if lacks_something || is_about_another_agent {
        return None;
    }
    let conversation = rules
        .conversation
        .iter()
        .find_map(|name| text_at(&payload, name))?;
    let main_conversation = rules
        .main_conversation
        .as_ref()
        .filter(|main| main.called == conversation);
    let Some(main) = main_conversation else {
        return Some(conversation);
    };
    let owner = text_at(&payload, &main.belongs_to)?;
    Some(format!("{conversation}:{owner}"))
}

fn text_at(payload: &Value, name: &str) -> Option<String> {
    name.split(NAME_SEPARATOR)
        .try_fold(payload, |value, part| value.get(part))?
        .as_str()
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}
