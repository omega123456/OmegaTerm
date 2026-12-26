use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead as _, BufReader, Read as _};
use std::iter;
use std::path::Path;
use std::time::{Duration, Instant};

use serde::Deserialize;

use super::records::RunningSession;
use crate::agents::conversations::{is_usable, transcript_in};
use crate::contract::background_agents::{BackgroundAgentId, BackgroundStarter};
use crate::contract::identifiers::PaneId;

const TIME_FOR_A_TRANSCRIPT_TO_APPEAR: Duration = Duration::from_secs(10);
const LONGEST_BEGINNING: u64 = 64 * 1024;
const LINK_KIND: &str = "derived-from";
const MOST_STARTERS_ABOVE: usize = 32;

#[derive(Debug, Default)]
pub struct SeenConversations {
    pub in_open_panes: BTreeMap<String, PaneId>,
    pub in_closed_panes: HashSet<String>,
}

#[derive(Default)]
pub(super) struct Starters {
    links: HashMap<BackgroundAgentId, StarterLink>,
}

struct StarterLink {
    first_seen: Instant,
    conversations: HashSet<String>,
    starter: Option<String>,
}

#[derive(Deserialize)]
struct TranscriptEntry {
    #[serde(rename = "type")]
    kind: String,
    sessions: Vec<LinkedSession>,
}

#[derive(Deserialize)]
struct LinkedSession {
    id: String,
}

impl StarterLink {
    fn first_seen(now: Instant) -> Self {
        Self {
            first_seen: now,
            conversations: HashSet::new(),
            starter: None,
        }
    }

    fn may_still_appear(&self, now: Instant) -> bool {
        let waited = now.saturating_duration_since(self.first_seen);
        self.starter.is_none() && waited <= TIME_FOR_A_TRANSCRIPT_TO_APPEAR
    }
}

impl Starters {
    pub(super) fn look_up(&mut self, search: &StarterSearch<'_>) {
        let StarterSearch { session, now, .. } = *search;
        let link = self
            .links
            .entry(session.id.clone())
            .or_insert_with(|| StarterLink::first_seen(now));
        link.conversations.insert(session.conversation.clone());
        if link.may_still_appear(now) {
            link.starter = search
                .transcripts
                .and_then(|transcripts| transcript_in(transcripts, &session.conversation))
                .and_then(|transcript| starter_named_in(&transcript));
        }
    }

    pub(super) fn may_still_appear(&self, session: &BackgroundAgentId, now: Instant) -> bool {
        self.links
            .get(session)
            .is_some_and(|link| link.may_still_appear(now))
    }

    pub(super) fn starter_of(
        &self,
        session: &BackgroundAgentId,
        seen: &SeenConversations,
    ) -> Option<BackgroundStarter> {
        let first = self.links.get(session)?.starter.as_deref();
        let starters: Vec<&str> = iter::successors(first, |starter| self.starter_behind(starter))
            .take(MOST_STARTERS_ABOVE)
            .collect();
        let open_pane = starters
            .iter()
            .find_map(|starter| seen.in_open_panes.get(*starter));
        if let Some(pane) = open_pane {
            return Some(BackgroundStarter::Pane(*pane));
        }
        starters
            .iter()
            .any(|starter| seen.in_closed_panes.contains(*starter))
            .then_some(BackgroundStarter::ClosedPane)
    }

    fn starter_behind(&self, conversation: &str) -> Option<&str> {
        self.links
            .values()
            .find(|link| link.conversations.contains(conversation))?
            .starter
            .as_deref()
    }
}

#[derive(Clone, Copy)]
pub(super) struct StarterSearch<'search> {
    pub session: &'search RunningSession,
    pub transcripts: Option<&'search Path>,
    pub now: Instant,
}

fn starter_named_in(transcript: &Path) -> Option<String> {
    let beginning = File::open(transcript).ok()?.take(LONGEST_BEGINNING);
    BufReader::new(beginning)
        .split(b'\n')
        .map_while(Result::ok)
        .filter_map(|line| serde_json::from_slice::<TranscriptEntry>(&line).ok())
        .find(|entry| entry.kind == LINK_KIND)
        .and_then(|entry| entry.sessions.into_iter().next())
        .map(|session| session.id)
        .filter(|conversation| is_usable(conversation))
}
