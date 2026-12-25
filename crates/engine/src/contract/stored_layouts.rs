use std::fmt;

use jiff::Timestamp;
use jiff::civil::DateTime;
use serde::{Deserialize, Serialize};

use super::layout::Layout;

pub const MOST_DAILY_SNAPSHOTS: usize = 10;
pub const MOST_MANUAL_SNAPSHOTS: usize = 5;

#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct StoredLayoutId(String);

impl StoredLayoutId {
    pub fn from_file_name(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for StoredLayoutId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SavedLayout {
    pub id: StoredLayoutId,
    pub name: String,
    pub last_used: Timestamp,
    pub layout: Layout,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub id: StoredLayoutId,
    pub taken: DateTime,
    pub layout: Layout,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshots {
    pub daily: Vec<Snapshot>,
    pub manual: Vec<Snapshot>,
    pub way_back: Option<WayBack>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct WayBack {
    pub replacement: Replacement,
    pub layout: Layout,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Replacement {
    Loaded(String),
    Reloaded(String),
    Restored,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LayoutsRequest {
    Save(NamedLayout),
    Rename { id: StoredLayoutId, name: String },
    MarkUsed(StoredLayoutId),
    Delete(StoredLayoutId),
}

#[derive(Clone, Debug, PartialEq)]
pub struct NamedLayout {
    pub id: StoredLayoutId,
    pub name: String,
    pub layout: Layout,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SnapshotsRequest {
    Take(Layout),
    KeepWayBack(WayBack),
    ForgetWayBack,
}
