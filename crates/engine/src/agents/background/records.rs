use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::Deserialize;

use super::read_files::ReadFiles;
use super::rules::BackgroundRules;
use crate::agents::conversations::is_usable;
use crate::agents::login::Login;
use crate::agents::programs::ProgramSource;
use crate::agents::resumable::AgentLogin;
use crate::contract::agents::AgentStatus;
use crate::contract::background_agents::BackgroundAgentId;

const RECORD_EXTENSION: &str = "json";
const BACKGROUND_KIND: &str = "bg";

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SessionRecord {
    pid: u32,
    session_id: String,
    started_at: u64,
    kind: String,
    job_id: String,
    cwd: PathBuf,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct JobRecord {
    state: String,
}

#[derive(Clone, Debug)]
pub(super) struct RunningSession {
    pub id: BackgroundAgentId,
    pub login: Login,
    pub conversation: String,
    pub name: Option<String>,
    pub folder: PathBuf,
    pub status: AgentStatus,
    pub started: SystemTime,
}

#[derive(Default)]
pub(super) struct SessionRecords {
    sessions: ReadFiles<SessionRecord>,
    jobs: ReadFiles<JobRecord>,
}

pub(super) struct RecordSearch<'search> {
    pub login: &'search AgentLogin,
    pub rules: &'search BackgroundRules,
    pub programs: &'search dyn ProgramSource,
}

impl SessionRecords {
    pub(super) fn running_in(&mut self, search: &RecordSearch<'_>) -> Vec<RunningSession> {
        let folder = search.rules.records_in(&search.login.login.folder);
        let records: Vec<SessionRecord> = files_in(&folder)
            .iter()
            .filter_map(|file| self.sessions.content_of(file))
            .filter(|record| record.is_usable() && record.is_running(search.programs))
            .collect();
        records
            .into_iter()
            .map(|record| self.running_session(record, search))
            .collect()
    }

    fn running_session(
        &mut self,
        record: SessionRecord,
        search: &RecordSearch<'_>,
    ) -> RunningSession {
        let login = &search.login.login;
        let job = search.rules.state_of(&record.job_id, &login.folder);
        let state = self.jobs.content_of(&job).map(|job| job.state);
        RunningSession {
            id: BackgroundAgentId {
                agent: search.login.agent.clone(),
                login_folder: login.own_folder(),
                session: record.job_id,
            },
            login: login.clone(),
            conversation: record.session_id,
            name: record.name.filter(|name| !name.trim().is_empty()),
            folder: record.cwd,
            status: status_named(state.as_deref()),
            started: SystemTime::UNIX_EPOCH + Duration::from_millis(record.started_at),
        }
    }
}

impl SessionRecord {
    fn is_usable(&self) -> bool {
        self.kind == BACKGROUND_KIND && is_usable(&self.job_id) && is_usable(&self.session_id)
    }

    fn is_running(&self, programs: &dyn ProgramSource) -> bool {
        let recorded_second = Duration::from_millis(self.started_at).as_secs();
        programs
            .second_of_start(self.pid)
            .is_some_and(|started| started <= recorded_second)
    }
}

fn files_in(records: &Path) -> Vec<PathBuf> {
    let Ok(files) = fs::read_dir(records) else {
        return Vec::new();
    };
    files
        .filter_map(Result::ok)
        .map(|file| file.path())
        .filter(|file| file.extension().is_some_and(|end| end == RECORD_EXTENSION))
        .collect()
}

fn status_named(state: Option<&str>) -> AgentStatus {
    match state {
        Some("blocked") => AgentStatus::NeedsYou,
        Some("done") => AgentStatus::Done,
        Some("failed") => AgentStatus::Failed,
        Some("stopped") => AgentStatus::Stopped,
        _ => AgentStatus::Working,
    }
}
