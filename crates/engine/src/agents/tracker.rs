use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use super::catalogue::Catalogue;
use super::command_name::program_name;
use super::notice_board::NoticeBoard;
use super::pane_watch::has_something_running;
use super::programs::{ProgramSource, RunningProgram};
use super::rules::RuleLibrary;
use super::tracked_pane::{FoundAgent, Scene, Search, TrackedPane};
use crate::contract::activity::FinishedCommand;
use crate::contract::agents::{AgentReport, PaneFacts, PaneProcesses};
use crate::contract::identifiers::PaneId;
use crate::contract::notices::{CommandNotice, Notice, NoticeEvent, NoticeKind, NoticeRequest};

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

#[derive(Debug, Default)]
pub struct TrackerUpdate {
    pub reports: Vec<PaneReport>,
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
        }
    }

    pub fn use_library(&mut self, library: RuleLibrary) {
        self.knowledge.library = library;
        self.must_read_all_screens = true;
    }

    pub fn answer(&mut self, request: NoticeRequest) -> Option<NoticeEvent> {
        self.notices.answer(request)
    }

    pub fn note_finished_command(&mut self, pane: PaneId, finished: FinishedCommand) {
        self.tracked(pane).note_finished_command(finished);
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
        self.look_for_agents_when_due(panes, moment.instant);
        for facts in panes {
            let change = self.update_pane(facts, moment);
            update.reports.extend(change.report);
            update.notices.extend(change.notice);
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

    fn look_for_agents_when_due(&mut self, panes: &[PaneFacts], now: Instant) {
        let busy_panes: Vec<&PaneFacts> = panes
            .iter()
            .filter(|facts| has_something_running(facts))
            .collect();
        let is_too_early = self
            .last_pass
            .is_some_and(|last_pass| now < last_pass + TIME_BETWEEN_PASSES);
        if busy_panes.is_empty() || is_too_early {
            return;
        }
        self.last_pass = Some(now);
        self.look_for_agents(&busy_panes, now);
    }

    fn look_for_agents(&mut self, busy_panes: &[&PaneFacts], now: Instant) {
        let processes: Vec<PaneProcesses> = busy_panes
            .iter()
            .map(|facts| facts.processes.clone())
            .collect();
        let programs = self.programs.programs_in(&processes);
        for (facts, programs) in busy_panes.iter().zip(programs) {
            let found = self.agent_among(&programs);
            let search = Search {
                programs: self.programs.as_ref(),
                facts,
                now,
            };
            self.panes
                .entry(facts.pane)
                .or_default()
                .check_agent(found, &search);
        }
    }

    fn agent_among(&self, programs: &[RunningProgram]) -> Option<FoundAgent> {
        programs.iter().find_map(|program| {
            let agent = self.knowledge.catalogue.agent_running_as(program)?;
            Some(FoundAgent {
                agent,
                program: program.id,
            })
        })
    }

    fn update_pane(&mut self, facts: &PaneFacts, moment: Moment) -> PaneChange {
        let scene = Scene {
            library: &self.knowledge.library,
            must_read_again: self.must_read_all_screens,
            now: moment.instant,
        };
        let tracked = self.panes.entry(facts.pane).or_default();
        let new_report = tracked.update(facts, &scene);
        let finished = tracked.take_command_to_tell_about(facts, moment.instant);
        let about_agent = new_report
            .as_ref()
            .filter(|new_report| new_report.has_new_status)
            .and_then(|new_report| new_report.report.as_ref())
            .and_then(|report| notice_about(report, facts, moment.clock));
        let news = PaneNews {
            about_agent,
            about_command: finished.map(|finished| CommandNotice {
                pane: facts.pane,
                program: finished.text.as_deref().and_then(program_name),
                exit_status: finished.known_exit_status(),
                duration: finished.duration,
                place: facts.place.clone(),
                created: moment.clock,
            }),
        };
        PaneChange {
            notice: self.update_notices(news, facts),
            report: new_report.map(|new_report| PaneReport {
                pane: facts.pane,
                report: new_report.report,
            }),
        }
    }

    fn update_notices(&mut self, news: PaneNews, facts: &PaneFacts) -> Option<NoticeEvent> {
        if facts.visibility.can_person_see_it() {
            return self.notices.mark_read(facts.pane);
        }
        if let Some(notice) = news.about_agent {
            return Some(self.notices.add(notice));
        }
        news.about_command
            .map(|notice| self.notices.add_command(notice))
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

struct PaneNews {
    about_agent: Option<Notice>,
    about_command: Option<CommandNotice>,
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
