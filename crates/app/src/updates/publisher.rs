use std::{env, io};

use cargo_packager_updater::{Config, Update, UpdaterBuilder};
use omegaterm_engine::agents::rule_updates::{SignatureError, SignedFile, SigningKey};
use semver::Version;
use thiserror::Error;
use url::Url;

const PROJECT_KEY: &str = include_str!("../../../../packaging/update-key.pub");
const FEED: &str = "https://github.com/omega123456/OmegaTerm/releases/latest/download/latest.json";
const NAME_PART_SEPARATOR: char = '_';

#[derive(Debug, Error)]
pub enum UpdateError {
    #[error("{0}")]
    Updater(#[from] cargo_packager_updater::Error),
    #[error("the update is not signed by the project: {0}")]
    NotSigned(#[from] SignatureError),
    #[error("the update was signed as \"{signed_name}\", which is not version {version}")]
    SignedForAnotherVersion {
        signed_name: String,
        version: Version,
    },
    #[error("the version number cannot be read: {0}")]
    UnreadableVersion(#[from] semver::Error),
    #[error("the work on the update ended early")]
    Interrupted,
    #[error("a file could not be used: {0}")]
    File(#[from] io::Error),
}

#[derive(Clone, Debug)]
pub struct UpdatePublisher {
    pub feed: Url,
    pub key: String,
}

impl UpdatePublisher {
    pub fn project() -> Result<Self, url::ParseError> {
        Ok(Self {
            feed: Url::parse(FEED)?,
            key: PROJECT_KEY.trim().into(),
        })
    }

    pub fn find_newer_than(&self, running: &Version) -> Result<Option<Update>, UpdateError> {
        let config = Config {
            endpoints: vec![self.feed.clone()],
            pubkey: self.key.clone(),
            windows: None,
        };
        let updater = UpdaterBuilder::new(running.clone(), config)
            .executable_path(env::current_exe()?)
            .build()?;
        Ok(updater.check()?)
    }

    pub fn check(&self, version: &Version, signed: &SignedFile) -> Result<(), UpdateError> {
        let name = SigningKey::from_packager_text(&self.key)?.check(signed)?;
        let version_text = version.to_string();
        if name
            .0
            .split(NAME_PART_SEPARATOR)
            .any(|part| part == version_text)
        {
            return Ok(());
        }
        Err(UpdateError::SignedForAnotherVersion {
            signed_name: name.0,
            version: version.clone(),
        })
    }
}
