use serde::Deserialize;
use thiserror::Error;

const PART_SEPARATOR: char = '.';

#[derive(Clone, Debug, Default, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(try_from = "String")]
pub struct RuleVersion {
    parts: Vec<u64>,
}

#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[error("\"{0}\" is not a version made of numbers and dots")]
pub struct UnknownVersion(String);

impl TryFrom<String> for RuleVersion {
    type Error = UnknownVersion;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let parts: Result<Vec<u64>, _> = text.split(PART_SEPARATOR).map(str::parse).collect();
        let mut parts = parts.map_err(|_| UnknownVersion(text))?;
        while parts.last() == Some(&0) {
            parts.pop();
        }
        Ok(Self { parts })
    }
}
