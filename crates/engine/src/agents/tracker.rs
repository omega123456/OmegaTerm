use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use super::catalogue::Catalogue;
use super::notice_board::NoticeBoard;
use super::pane_watch::has_something_running;
use super::programs::ProgramSource;
use super::resumable::{AgentLogin, AgentSight, ConversationPlaces, ResumableAgents};
use super::rules::RuleLibrary;
use super::tracked_pane::{FoundAgent, Scene, Search, TrackedPane};
use crate::contract::agents::{AgentReport, PaneFacts, PaneProcesses};
use crate::contract::identifiers::PaneId;
use crate::contract::layout::PaneAgent;
use crate::contract::notices::{Notice, NoticeEvent, NoticeKind, NoticeRequest};

const TIME_BETWEEN_PASSES: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug)]
pub struct Moment {
    pub instant: Instant,
    pub clock: SystemTime,
}

impl Moment {
    pub fn now() -> Self {
        Self {
            instant: Instant::now(),
            clock: SystemTime::now(),
        }
    }
}

#[derive(Debug)]
pub struct AgentKnowledge {
    pub catalogue: Arc<Catalogue>,
    pub library: RuleLibrary,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PaneReport {
    pub pane: PaneId,
    pub report: Option<AgentReport>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResumableChange {
    pub pane: PaneId,
    pub agent: Option<PaneAgent>,
}

#[derive(Debug, Default)]
pub struct TrackerUpdate {
    pub reports: Vec<PaneReport>,
    pub resumable: Vec<ResumableChange>,
    pub new_logins: Vec<AgentLogin>,
    pub notices: Vec<NoticeEvent>,
    pub next_update: Option<Instant>,
}

pub struct AgentTracker {
    knowledge: AgentKnowledge,
    programs: Box<dyn ProgramSource>,
    last_pass: Option<Instant>,
    must_read_all_screens: bool,
    panes: HashMap<PaneId, TrackedPane>,
    notices: NoticeBoard,
    resumable: Option<ResumableAgents>,
}

impl AgentTracker {
    pub fn new(knowledge: AgentKnowledge, programs: Box<dyn ProgramSource>) -> Self {
        Self {
            knowledge,
            programs,
            last_pass: None,
            must_read_all_screens: false,
            panes: HashMap::new(),
            notices: NoticeBoard::default(),
            resumable: None,
        }
    }

    pub fn remember_conversations(&mut self, places: ConversationPlaces) {
        let catalogue = Arc::clone(&self.knowledge.catalogue);
        self.resumable = Some(ResumableAgents::new(catalogue, places));
    }

    pub fn use_library(&mut self, library: RuleLibrary) {
        self.knowledge.library = library;
        self.must_read_all_screens = true;
    }

    pub fn answer(&mut self, request: NoticeRequest) -> Option<NoticeEvent> {
        self.notices.answer(request)
    }

    pub fn update(&mut self, panes: &[PaneFacts], moment: Moment) -> TrackerUpdate {
        let mut update = TrackerUpdate {
            notices: self.forget_closed_panes(panes),
            ..TrackerUpdate::default()
        };
        for facts in panes {
            self.tracked(facts.pane)
                .check_command(facts, moment.instant);
        }
        update.new_logins = self.look_for_agents_when_due(panes, moment.instant);
        for facts in panes {
            let change = self.update_pane(facts, moment);
            update.reports.extend(change.report);
            update.notices.extend(change.notice);
            update.resumable.extend(self.resumable_change(facts));
        }
        self.must_read_all_screens = false;
        update.next_update = self.next_update(panes);
        update
    }

    fn tracked(&mut self, pane: PaneId) -> &mut TrackedPane {
        self.panes.entry(pane).or_default()
    }

    fn forget_closed_panes(&mut self, panes: &[PaneFacts]) -> Vec<NoticeEvent> {
        let open_panes: HashSet<PaneId> = panes.iter().map(|facts| facts.pane).collect();
        self.panes
            .extract_if(|pane, _| !open_panes.contains(pane))
            .filter_map(|(pane, _)| self.notices.remove(pane))
            .collect()
    }

    fn resumable_change(&mut self, facts: &PaneFacts) -> Option<ResumableChange> {
        self.resumable.as_ref()?;
        let report = self.tracked(facts.pane).resumable.new_report(facts)?;
        Some(ResumableChange {
            pane: facts.pane,
            agent: report.agent,
        })
    }

    fn look_for_agents_when_due(&mut self, panes: &[PaneFacts], now: Instant) -> Vec<AgentLogin> {
        let busy_panes: Vec<&PaneFacts> = panes
            .iter()
            .filter(|facts| has_something_running(facts))
            .collect();
        let is_too_early = self
            .last_pass
            .is_some_and(|last_pass| now < last_pass + TIME_BETWEEN_PASSES);
        if busy_panes.is_empty() || is_too_early {
            return Vec::new();
        }
        self.last_pass = Some(now);
        self.look_for_agents(&busy_panes, now)
    }

    fn look_for_agents(&mut self, busy_panes: &[&PaneFacts], now: Instant) -> Vec<AgentLogin> {
        let processes: Vec<PaneProcesses> = busy_panes
            .iter()
            .map(|facts| facts.processes.clone())
            .collect();
        let programs = self.programs.programs_in(&processes);
        let mut new_logins = Vec::new();
        for (facts, running) in busy_panes.iter().zip(&programs) {
            let found = FoundAgent::among(running, &self.knowledge.catalogue);
            let sight = AgentSight {
                agents: self.resumable.as_ref(),
                found: found.as_ref(),
                search: Search {
                    programs: self.programs.as_ref(),
                    facts,
                    running,
                    now,
                },
            };
            let tracked = self.panes.entry(facts.pane).or_default();
            new_logins.extend(tracked.look_at(&sight));
        }
        new_logins
    }

    fn update_pane(&mut self, facts: &PaneFacts, moment: Moment) -> PaneChange {
        let scene = Scene {
            library: &self.knowledge.library,
            must_read_again: self.must_read_all_screens,
            now: moment.instant,
        };
        let new_report = self
            .panes
            .entry(facts.pane)
            .or_default()
            .update(facts, &scene);
        let new_notice = new_report
            .as_ref()
            .filter(|new_report| new_report.has_new_status)
            .and_then(|new_report| new_report.report.as_ref())
            .and_then(|report| notice_about(report, facts, moment.clock));
        PaneChange {
            notice: self.update_notices(new_notice, facts),
            report: new_report.map(|new_report| PaneReport {
                pane: facts.pane,
                report: new_report.report,
            }),
        }
    }

    fn update_notices(
        &mut self,
        new_notice: Option<Notice>,
        facts: &PaneFacts,
    ) -> Option<NoticeEvent> {
        if facts.visibility.can_person_see_it() {
            return self.notices.mark_read(facts.pane);
        }
        new_notice.map(|notice| self.notices.add(notice))
    }

    fn next_update(&self, panes: &[PaneFacts]) -> Option<Instant> {
        let next_pass = panes
            .iter()
            .any(has_something_running)
            .then_some(self.last_pass)
            .flatten()
            .map(|last_pass| last_pass + TIME_BETWEEN_PASSES);
        panes
            .iter()
            .filter_map(|facts| self.panes.get(&facts.pane)?.next_update(facts))
            .chain(next_pass)
            .min()
    }
}

struct PaneChange {
    report: Option<PaneReport>,
    notice: Option<NoticeEvent>,
}

fn notice_about(report: &AgentReport, facts: &PaneFacts, created: SystemTime) -> Option<Notice> {
    let kind = NoticeKind::for_status(report.status)?;
    Some(Notice {
        pane: facts.pane,
        kind,
        agent: Arc::clone(&report.agent),
        place: facts.place.clone(),
        created,
        is_read: !kind.asks_for_attention(),
    })
}
