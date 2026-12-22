use serde::Deserialize;
use thiserror::Error;

use super::check::{CheckError, CheckText};
use super::region::Region;
use super::rule_set::{Rule, RuleAnswer, RuleSet};
use super::version::RuleVersion;
use crate::contract::agents::AgentId;

const ENGINE_VERSION: u32 = 3;
const OLDEST_ENGINE_VERSION: u32 = 1;
const TOP_LINES_ENGINE_VERSION: u32 = 3;

#[derive(Debug, Error)]
pub enum RuleFileError {
    #[error("the file needs version {needed} of the rule engine, and this is {ENGINE_VERSION}")]
    NeedsNewerEngine { needed: u32 },
    #[error("the file cannot be read: {0}")]
    Unreadable(#[from] toml_edit::de::Error),
    #[error("the file has no rules")]
    NoRules,
    #[error("rule \"{rule}\" skips an update but has a state other than \"unknown\"")]
    SkipsWithState { rule: String },
    #[error("rule \"{rule}\" uses top_non_empty_lines, which needs version 3 of the engine")]
    RegionNeedsNewerEngine { rule: String },
    #[error("rule \"{rule}\": {reason}")]
    InvalidCheck { rule: String, reason: CheckError },
}

#[derive(Debug, Deserialize)]
struct EngineRequirement {
    #[serde(default = "oldest_engine_version")]
    min_engine_version: u32,
}

const fn oldest_engine_version() -> u32 {
    OLDEST_ENGINE_VERSION
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
enum RuleState {
    Blocked,
    Working,
    Idle,
    Unknown,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleFileText {
    id: AgentId,
    #[serde(default)]
    version: RuleVersion,
    min_engine_version: Option<u32>,
    #[serde(rename = "updated_at")]
    _updated_at: Option<String>,
    #[serde(default)]
    aliases: Vec<AgentId>,
    #[serde(default)]
    rules: Vec<RuleText>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleText {
    id: String,
    state: Option<RuleState>,
    #[serde(default)]
    priority: i32,
    #[serde(default)]
    region: Region,
    #[serde(default)]
    skip_state_update: bool,
    #[serde(default, rename = "visible_blocker")]
    _visible_blocker: bool,
    #[serde(default, rename = "visible_working")]
    _visible_working: bool,
    #[serde(default, rename = "visible_idle")]
    _visible_idle: bool,
    #[serde(default)]
    contains: Vec<String>,
    #[serde(default)]
    regex: Vec<String>,
    #[serde(default)]
    line_regex: Vec<String>,
    #[serde(default)]
    all: Vec<CheckText>,
    #[serde(default)]
    any: Vec<CheckText>,
    #[serde(default)]
    not: Vec<CheckText>,
}

impl RuleText {
    fn answer(&self) -> Result<RuleAnswer, RuleFileError> {
        match (self.skip_state_update, self.state) {
            (true, Some(RuleState::Unknown)) => Ok(RuleAnswer::KeepStatus),
            (true, _) => Err(RuleFileError::SkipsWithState {
                rule: self.id.clone(),
            }),
            (false, Some(RuleState::Blocked)) => Ok(RuleAnswer::NeedsYou),
            (false, Some(RuleState::Working)) => Ok(RuleAnswer::Working),
            (false, Some(RuleState::Idle)) => Ok(RuleAnswer::Idle),
            (false, Some(RuleState::Unknown) | None) => Ok(RuleAnswer::Nothing),
        }
    }

    fn into_rule(self) -> Result<Rule, RuleFileError> {
        let answer = self.answer()?;
        let check = CheckText {
            contains: self.contains,
            regex: self.regex,
            line_regex: self.line_regex,
            all: self.all,
            any: self.any,
            not: self.not,
        };
        Ok(Rule {
            priority: self.priority,
            region: self.region,
            check: super::check::Check::new(&check).map_err(|reason| {
                RuleFileError::InvalidCheck {
                    rule: self.id,
                    reason,
                }
            })?,
            answer,
        })
    }
}

#[derive(Debug)]
pub struct RuleFile {
    id: AgentId,
    aliases: Vec<AgentId>,
    version: RuleVersion,
    rules: RuleSet,
}

impl RuleFile {
    pub fn parse(text: &str) -> Result<Self, RuleFileError> {
        let requirement: EngineRequirement = toml_edit::de::from_str(text)?;
        let needed = requirement.min_engine_version;
        if needed > ENGINE_VERSION {
            return Err(RuleFileError::NeedsNewerEngine { needed });
        }
        Self::from_file_text(toml_edit::de::from_str(text)?)
    }

    fn from_file_text(file: RuleFileText) -> Result<Self, RuleFileError> {
        if file.rules.is_empty() {
            return Err(RuleFileError::NoRules);
        }
        let declared_engine = file.min_engine_version.unwrap_or(ENGINE_VERSION);
        if let Some(rule) = rule_with_too_new_region(&file.rules, declared_engine) {
            return Err(RuleFileError::RegionNeedsNewerEngine {
                rule: rule.id.clone(),
            });
        }
        let rules: Result<Vec<Rule>, RuleFileError> =
            file.rules.into_iter().map(RuleText::into_rule).collect();
        Ok(Self {
            id: file.id,
            aliases: file.aliases,
            version: file.version,
            rules: RuleSet::new(rules?),
        })
    }

    pub const fn id(&self) -> &AgentId {
        &self.id
    }

    pub const fn version(&self) -> &RuleVersion {
        &self.version
    }

    pub fn is_for(&self, agent: &AgentId) -> bool {
        self.id == *agent || self.aliases.contains(agent)
    }

    pub fn into_rules(self) -> RuleSet {
        self.rules
    }
}

fn rule_with_too_new_region(rules: &[RuleText], declared_engine: u32) -> Option<&RuleText> {
    if declared_engine >= TOP_LINES_ENGINE_VERSION {
        return None;
    }
    rules
        .iter()
        .find(|rule| matches!(rule.region, Region::TopNonEmptyLines(_)))
}
