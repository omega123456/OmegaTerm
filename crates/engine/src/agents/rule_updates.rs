use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use log::warn;
use reqwest::blocking::Client;
use serde::Deserialize;
use tempfile::NamedTempFile;
use thiserror::Error;

pub use super::signature::{SignatureError, SignedFile, SigningKey};

use super::catalogue::Catalogue;
use super::rules::{RuleFile, RuleProblem};
use crate::contract::agents::AgentId;
use crate::contract::settings::TerminalSettings;
use crate::folders::PersonalFolders;

const PROJECT_KEY: &str = include_str!("../../../../packaging/update-key.pub");
const RULES_ADDRESS: &str =
    "https://github.com/omega123456/OmegaTerm/releases/download/agent-rules/agent-rules.json";
const SIGNATURE_ADDRESS: &str =
    "https://github.com/omega123456/OmegaTerm/releases/download/agent-rules/agent-rules.json.sig";
const LARGEST_DOWNLOAD_BYTES: u64 = 2_000_000;
const TIME_BETWEEN_CHECKS: Duration = Duration::from_hours(24);
const LAST_CHECK_FILE_NAME: &str = "last-check";

#[derive(Debug, Error)]
pub enum DownloadError {
    #[error("the server cannot be reached: {0}")]
    NotReached(#[from] reqwest::Error),
    #[error("the download stopped: {0}")]
    Stopped(#[from] io::Error),
    #[error("the download is larger than {LARGEST_DOWNLOAD_BYTES} bytes")]
    TooLarge,
}

#[derive(Debug, Error)]
pub enum RuleUpdateError {
    #[error("the agent rules could not be downloaded: {0}")]
    NotDownloaded(#[from] DownloadError),
    #[error("the downloaded agent rules are not signed by the project: {0}")]
    NotSigned(#[from] SignatureError),
    #[error("the downloaded agent rules cannot be read: {0}")]
    Unreadable(#[from] serde_json::Error),
    #[error("the downloaded agent rules could not be saved: {0}")]
    NotSaved(#[from] io::Error),
}

pub trait RuleSource: Send {
    fn download(&self) -> Result<SignedFile, DownloadError>;
}

#[derive(Clone, Debug)]
pub struct PublishedRules {
    pub rules_address: String,
    pub signature_address: String,
}

impl Default for PublishedRules {
    fn default() -> Self {
        Self {
            rules_address: RULES_ADDRESS.into(),
            signature_address: SIGNATURE_ADDRESS.into(),
        }
    }
}

impl RuleSource for PublishedRules {
    fn download(&self) -> Result<SignedFile, DownloadError> {
        let client = Client::builder().https_only(true).build()?;
        let signature = download_from(&client, &self.signature_address)?;
        Ok(SignedFile {
            contents: download_from(&client, &self.rules_address)?,
            signature: String::from_utf8_lossy(&signature).into_owned(),
        })
    }
}

fn download_from(client: &Client, address: &str) -> Result<Vec<u8>, DownloadError> {
    let answer = client.get(address).send()?.error_for_status()?;
    read_limited(answer)
}

pub fn read_limited(source: impl Read) -> Result<Vec<u8>, DownloadError> {
    let mut contents = Vec::new();
    let length = source
        .take(LARGEST_DOWNLOAD_BYTES + 1)
        .read_to_end(&mut contents)?;
    if u64::try_from(length).is_ok_and(|length| length <= LARGEST_DOWNLOAD_BYTES) {
        return Ok(contents);
    }
    Err(DownloadError::TooLarge)
}

#[derive(Debug, Deserialize)]
struct RuleBundle {
    files: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct InstalledRules {
    pub agents: Vec<AgentId>,
    pub problems: Vec<RuleProblem>,
}

pub struct RuleUpdates {
    catalogue: Arc<Catalogue>,
    folder: PathBuf,
    publisher: Publisher,
}

pub struct Publisher {
    pub key: SigningKey,
    pub source: Box<dyn RuleSource>,
}

impl Publisher {
    pub fn project() -> Result<Self, SignatureError> {
        Ok(Self {
            key: SigningKey::from_packager_text(PROJECT_KEY)?,
            source: Box::new(PublishedRules::default()),
        })
    }
}

impl RuleUpdates {
    pub fn new(catalogue: Arc<Catalogue>, folders: &PersonalFolders, publisher: Publisher) -> Self {
        Self {
            catalogue,
            folder: folders.downloaded_agent_rules(),
            publisher,
        }
    }

    pub fn install_if_due(
        &self,
        settings: &TerminalSettings,
        now: SystemTime,
    ) -> Result<InstalledRules, RuleUpdateError> {
        if !settings.daily_agent_rules || !self.is_due(now) {
            return Ok(InstalledRules::default());
        }
        let signed = self.publisher.source.download()?;
        self.remember_check(now)?;
        self.publisher.key.check(&signed)?;
        self.install(serde_json::from_slice(&signed.contents)?)
    }

    fn is_due(&self, now: SystemTime) -> bool {
        let Some(last_check) = self.last_check() else {
            return true;
        };
        now.duration_since(last_check)
            .map_or(true, |elapsed| elapsed >= TIME_BETWEEN_CHECKS)
    }

    fn last_check(&self) -> Option<SystemTime> {
        let text = fs::read_to_string(self.last_check_file()).ok()?;
        let seconds = text.trim().parse().ok()?;
        UNIX_EPOCH.checked_add(Duration::from_secs(seconds))
    }

    fn remember_check(&self, now: SystemTime) -> io::Result<()> {
        let seconds = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        save(&self.last_check_file(), &seconds.to_string())
    }

    fn last_check_file(&self) -> PathBuf {
        self.folder.join(LAST_CHECK_FILE_NAME)
    }

    fn install(&self, bundle: RuleBundle) -> Result<InstalledRules, RuleUpdateError> {
        let mut installed = InstalledRules::default();
        for (name, text) in bundle.files {
            match RuleFile::parse(&text) {
                Ok(file) => installed.agents.extend(self.save_newer(&file, &text)?),
                Err(error) => installed.report(name, error.to_string()),
            }
        }
        Ok(installed)
    }

    fn save_newer(&self, file: &RuleFile, text: &str) -> io::Result<Option<AgentId>> {
        let agent = self
            .catalogue
            .descriptions()
            .map(|description| &description.id)
            .find(|agent| file.is_for(agent));
        let Some(agent) = agent else {
            return Ok(None);
        };
        let saved_file = self.folder.join(format!("{}.toml", agent.0));
        if !is_newer_than_saved(file, &saved_file) {
            return Ok(None);
        }
        save(&saved_file, text)?;
        Ok(Some(agent.clone()))
    }
}

impl InstalledRules {
    fn report(&mut self, file: String, reason: String) {
        warn!("refused the downloaded agent rules in {file}: {reason}");
        self.problems.push(RuleProblem { file, reason });
    }
}

fn is_newer_than_saved(file: &RuleFile, saved_file: &Path) -> bool {
    let saved = fs::read_to_string(saved_file)
        .ok()
        .and_then(|text| RuleFile::parse(&text).ok());
    saved.is_none_or(|saved| file.version() > saved.version())
}

fn save(path: &Path, text: &str) -> io::Result<()> {
    let folder = path.parent().unwrap_or(path);
    let mut unfinished_file = NamedTempFile::new_in(folder)?;
    unfinished_file.write_all(text.as_bytes())?;
    unfinished_file.persist(path)?;
    Ok(())
}
