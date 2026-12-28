use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use super::background::{BackgroundAgents, BackgroundSight, SeenConversations};
use super::catalogue::Catalogue;
use super::command_name::program_name;
use super::notice_board::NoticeBoard;
use super::pane_watch::has_something_running;
use super::programs::ProgramSource;
use super::resumable::{AgentLogin, AgentSight, ConversationPlaces, ResumableAgents};
use super::rules::RuleLibrary;
use super::session_view::ViewSight;
use super::tracked_pane::{FoundAgent, Scene, Search, TrackedPane};
use super::worktree_display::{WorktreeReports, WorktreeSight};
use crate::contract::activity::FinishedCommand;
use crate::contract::agents::{AgentReport, PaneFacts, PaneProcesses};
use crate::contract::background_agents::BackgroundAgent;
use crate::contract::events::AgentWorktree;
use crate::contract::identifiers::PaneId;
use crate::contract::layout::PaneAgent;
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

#[derive(Clone, Debug, PartialEq)]
pub struct ResumableChange {
    pub pane: PaneId,
    pub agent: Option<PaneAgent>,
}

#[derive(Debug, Default)]
pub struct TrackerUpdate {
    pub reports: Vec<PaneReport>,
    pub resumable: Vec<ResumableChange>,
    pub worktrees: HashMap<PaneId, TrackedWorktree>,
    pub new_logins: Vec<AgentLogin>,
    pub background_agents: Option<Vec<BackgroundAgent>>,
    pub notices: Vec<NoticeEvent>,
    pub next_update: Option<Instant>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrackedWorktree {
    pub place: AgentWorktree,
    pub(super) program: u32,
    pub(super) program_started: u64,
    pub(super) command_started: Option<Instant>,
}

pub struct TrackingPanes<'pass> {
    pub facts: &'pass [PaneFacts],
    pub local_folders: &'pass HashMap<PaneId, PathBuf>,
}

struct BusyPane<'pass> {
    facts: &'pass PaneFacts,
    local_folder: Option<&'pass Path>,
}

pub struct AgentTracker {
    knowledge: AgentKnowledge,
    programs: Box<dyn ProgramSource>,
    last_pass: Option<Instant>,
    must_read_all_screens: bool,
    panes: HashMap<PaneId, TrackedPane>,
    notices: NoticeBoard,
    resumable: Option<ResumableAgents>,
    worktrees: Option<WorktreeReports>,
    background: Option<BackgroundAgents>,
    closed_conversations: HashSet<String>,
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
            worktrees: None,
            background: None,
            closed_conversations: HashSet::new(),
        }
    }

    pub fn remember_conversations(&mut self, places: ConversationPlaces) {
        let catalogue = Arc::clone(&self.knowledge.catalogue);
        let home = places.home.clone();
        self.worktrees = Some(WorktreeReports::new(places.reports.clone(), home.clone()));
        self.background = Some(BackgroundAgents::new(Arc::clone(&catalogue), home));
        self.resumable = Some(ResumableAgents::new(catalogue, places));
    }

    pub fn look_for_background_agents_in(&mut self, logins: &[AgentLogin]) {
        if let Some(background) = &mut self.background {
            background.look_in(logins);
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
        self.update_with_folders(
            TrackingPanes {
                facts: panes,
                local_folders: &HashMap::new(),
            },
            moment,
        )
    }

    pub fn update_with_folders(
        &mut self,
        panes: TrackingPanes<'_>,
        moment: Moment,
    ) -> TrackerUpdate {
        let mut update = TrackerUpdate {
            notices: self.forget_closed_panes(panes.facts),
            ..TrackerUpdate::default()
        };
        for facts in panes.facts {
            let folder = panes.local_folders.get(&facts.pane).map(PathBuf::as_path);
            let tracked = self.tracked(facts.pane);
            tracked.check_command(facts, moment.instant);
            tracked
                .worktree
                .keep_while_in(folder, facts.command.running_since);
        }
        update.new_logins = self.look_for_agents_when_due(&panes, moment.instant);
        self.look_for_background_agents_in(&update.new_logins);
        update.background_agents = self.changed_background_agents(moment);
        self.follow_views(&panes);
        self.learn_conversations();
        for facts in panes.facts {
            let change = self.update_pane(facts, moment);
            update.reports.extend(change.report);
            update.notices.extend(change.notice);
            update.resumable.extend(self.resumable_change(facts));
        }
        update.worktrees = self
            .panes
            .iter()
            .filter_map(|(pane, tracked)| Some((*pane, tracked.displayed_worktree()?)))
            .collect();
        self.must_read_all_screens = false;
        update.next_update = self.next_update(panes.facts);
        update
    }

    pub(crate) fn worktree_is_current(&self, pane: PaneId) -> bool {
        let sources = self.panes.get(&pane).zip(self.worktrees.as_ref());
        sources.is_some_and(|(tracked, reports)| {
            tracked.worktree_is_current(reports, self.programs.as_ref())
        })
    }

    fn tracked(&mut self, pane: PaneId) -> &mut TrackedPane {
        self.panes.entry(pane).or_default()
    }

    fn changed_background_agents(&mut self, moment: Moment) -> Option<Vec<BackgroundAgent>> {
        let sight = BackgroundSight {
            programs: self.programs.as_ref(),
            conversations: self.seen_conversations(),
            attached: self
                .panes
                .values()
                .filter_map(|pane| pane.resumable.agent()?.background_agent())
                .collect(),
            has_open_view: self.panes.values().any(|pane| pane.resumable.is_view()),
            moment,
        };
        self.background.as_mut()?.look(&sight)
    }

    fn follow_views(&mut self, panes: &TrackingPanes<'_>) {
        let sources = self.background.as_mut().zip(self.worktrees.as_ref());
        let Some((background, reports)) = sources else {
            return;
        };
        for facts in panes.facts {
            let tracked = self.panes.entry(facts.pane).or_default();
            let shell_folder = panes.local_folders.get(&facts.pane).map(PathBuf::as_path);
            let sight = ViewSight {
                title: &facts.screen.title,
                shell_folder,
            };
            tracked.resumable.follow_view(background, sight);
            tracked.show_viewed_place(shell_folder, reports);
        }
    }

    fn learn_conversations(&mut self) {
        let Some(background) = &self.background else {
            return;
        };
        for pane in self.panes.values_mut() {
            pane.resumable.learn_conversation(background);
        }
    }

    fn seen_conversations(&self) -> SeenConversations {
        let oldest_first: BTreeMap<&PaneId, &TrackedPane> = self.panes.iter().collect();
        let in_open_panes = oldest_first.into_iter().flat_map(|(pane, tracked)| {
            let conversations = tracked.resumable.conversations().iter();
            conversations.map(|conversation| (conversation.clone(), *pane))
        });
        SeenConversations {
            in_open_panes: in_open_panes.collect(),
            in_closed_panes: self.closed_conversations.clone(),
        }
    }

    fn forget_closed_panes(&mut self, panes: &[PaneFacts]) -> Vec<NoticeEvent> {
        let open_panes: HashSet<PaneId> = panes.iter().map(|facts| facts.pane).collect();
        let closed: Vec<(PaneId, TrackedPane)> = self
            .panes
            .extract_if(|pane, _| !open_panes.contains(pane))
            .collect();
        for (_, tracked) in &closed {
            let conversations = tracked.resumable.conversations().iter().cloned();
            self.closed_conversations.extend(conversations);
        }
        closed
            .into_iter()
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

    fn look_for_agents_when_due(
        &mut self,
        panes: &TrackingPanes<'_>,
        now: Instant,
    ) -> Vec<AgentLogin> {
        let busy_panes: Vec<BusyPane<'_>> = panes
            .facts
            .iter()
            .filter(|facts| has_something_running(facts))
            .map(|facts| BusyPane {
                facts,
                local_folder: panes.local_folders.get(&facts.pane).map(PathBuf::as_path),
            })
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

    fn look_for_agents(&mut self, busy_panes: &[BusyPane<'_>], now: Instant) -> Vec<AgentLogin> {
        let processes: Vec<PaneProcesses> = busy_panes
            .iter()
            .map(|pane| pane.facts.processes.clone())
            .collect();
        let programs = self.programs.programs_in(&processes);
        let mut new_logins = Vec::new();
        let can_report = |found: &&FoundAgent| {
            self.knowledge
                .catalogue
                .hook_rules(&found.agent.id)
                .is_some_and(|rules| rules.folder_report.is_some())
        };
        for (pane, running) in busy_panes.iter().zip(&programs) {
            let facts = pane.facts;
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
            tracked.worktree.read(
                self.worktrees.as_ref(),
                WorktreeSight {
                    folder: pane.local_folder,
                    found: sight.found.filter(can_report),
                    search: &sight.search,
                },
            );
        }
        new_logins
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
            .chain(
                self.background
                    .as_ref()
                    .and_then(BackgroundAgents::next_look),
            )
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
