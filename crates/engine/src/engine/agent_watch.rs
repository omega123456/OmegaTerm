use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, unbounded};

use super::agent_hooks::AgentHooks;
use super::agent_rules::AgentRules;
use super::{EngineState, SessionPlaces, collect_facts, lock};
use crate::agents::resumable::{AgentLogin, ConversationPlaces};
use crate::agents::rules::RuleLibrary;
use crate::agents::tracker::{AgentTracker, Moment, PaneReport, TrackedWorktree, TrackingPanes};
use crate::command_line::session::PaneWatchFacts;
use crate::contract::activity::FinishedCommand;
use crate::contract::agents::{PaneFacts, PanePlace, PaneVisibility};
use crate::contract::events::{AgentWorktree, Event, EventReceiver, PaneEvent};
use crate::contract::identifiers::PaneId;
use crate::contract::layout::{Layout, Tab};
use crate::contract::notices::{NoticeEvent, NoticeRequest};
use crate::contract::requests::VisiblePanes;
use crate::contract::worktrees::name_matches_branch;

const TIME_FOR_OUTPUT_TO_SETTLE: Duration = Duration::from_millis(80);
const TIME_FOR_A_PANE_TO_END: Duration = Duration::from_millis(100);

pub(super) enum WatchMessage {
    FactsChanged,
    OutputArrived(PaneId),
    CommandFinished {
        pane: PaneId,
        finished: FinishedCommand,
    },
    PaneClosed,
    VisiblePanes(VisiblePanes),
    TabNames(TabNames),
    Notices(NoticeRequest),
    UseRules(RuleLibrary),
    Stop,
}

pub(super) type TabNames = HashMap<PaneId, TabName>;

#[derive(Clone, Default)]
pub(super) struct TabName {
    name: String,
    is_automatic: bool,
}

impl TabName {
    fn of(tab: &Tab) -> Self {
        Self {
            name: tab.name.clone(),
            is_automatic: tab.has_automatic_name(),
        }
    }

    fn place_of(&self, place: PanePlace) -> PanePlace {
        let names_another_project = self.is_automatic && place.project.as_ref() != Some(&self.name);
        PanePlace {
            tab_name: self.name.clone(),
            project: place.project.filter(|_| names_another_project),
            branch: place.branch.filter(|branch| !self.tells(branch)),
        }
    }

    fn tells(&self, branch: &str) -> bool {
        self.is_automatic && name_matches_branch(&self.name, branch)
    }
}

pub(super) struct AgentWatch {
    messages: Sender<WatchMessage>,
    thread: Option<JoinHandle<()>>,
}

pub(super) struct WatchSetup {
    pub places: SessionPlaces,
    pub state: Arc<Mutex<EngineState>>,
    pub send_event: EventReceiver,
    pub hooks: Option<Arc<AgentHooks>>,
}

impl AgentWatch {
    pub fn start(setup: WatchSetup) -> Self {
        let (messages, waiting_messages) = unbounded();
        let thread = thread::spawn(move || watch(setup, &waiting_messages));
        Self {
            messages,
            thread: Some(thread),
        }
    }

    pub fn tell(&self, message: WatchMessage) {
        let _ = self.messages.send(message);
    }

    pub fn messages(&self) -> Sender<WatchMessage> {
        self.messages.clone()
    }

    pub fn receiver_that_also_tells_the_watch(&self, send_event: EventReceiver) -> EventReceiver {
        let messages = self.messages();
        Arc::new(move |event| {
            let message = message_about(&event);
            let _ = message.map(|message| messages.send(message));
            send_event(event);
        })
    }
}

impl Drop for AgentWatch {
    fn drop(&mut self) {
        self.tell(WatchMessage::Stop);
        let has_failed = self
            .thread
            .take()
            .is_some_and(|thread| thread.join().is_err());
        if has_failed {
            log::warn!("the agent watch stopped with a mistake");
        }
    }
}

fn message_about(event: &Event) -> Option<WatchMessage> {
    let Event::Pane { pane, event } = event else {
        return None;
    };
    match event {
        PaneEvent::ScreenChanged(_)
        | PaneEvent::TitleChanged(_)
        | PaneEvent::ProgressChanged(_) => Some(WatchMessage::OutputArrived(*pane)),
        PaneEvent::Closed => Some(WatchMessage::PaneClosed),
        PaneEvent::CommandFinished(finished) => Some(WatchMessage::CommandFinished {
            pane: *pane,
            finished: finished.clone(),
        }),
        PaneEvent::ActivityChanged(_)
        | PaneEvent::ProjectChanged(_)
        | PaneEvent::BranchChanged(_)
        | PaneEvent::FolderChanged(_)
        | PaneEvent::ServerChanged(_) => Some(WatchMessage::FactsChanged),
        PaneEvent::AgentChanged(_)
        | PaneEvent::BellRang
        | PaneEvent::SelectionCopied(_)
        | PaneEvent::LinkFound(_)
        | PaneEvent::ShownFolderChanged(_)
        | PaneEvent::RepositoryChanged(_)
        | PaneEvent::RepositoryRefused(_)
        | PaneEvent::CommandLineChanged(_)
        | PaneEvent::ResumableAgentChanged(_)
        | PaneEvent::AgentWorktreeChanged(_)
        | PaneEvent::ServerSplitChanged(_)
        | PaneEvent::LoginNoticeChanged(_) => None,
    }
}

pub(super) fn tab_names_in(layout: &Layout) -> TabNames {
    layout
        .tabs
        .iter()
        .flat_map(|tab| {
            let panes = tab.splits.pane_ids();
            panes.into_iter().map(|pane| (pane, TabName::of(tab)))
        })
        .collect()
}

fn watch(setup: WatchSetup, messages: &Receiver<WatchMessage>) {
    let tracker = AgentRules::load(&setup.places).and_then(|rules| rules.tracker());
    match tracker {
        Ok(mut tracker) => {
            tracker.remember_conversations(ConversationPlaces {
                home: setup.places.home.clone(),
                reports: setup.places.folders.conversations(),
            });
            if let Some(hooks) = &setup.hooks {
                tracker.look_for_background_agents_in(&hooks.known_background_logins());
            }
            Watcher::new(tracker, setup).run(messages);
        }
        Err(error) => log::error!("agents can't be recognised: {error}"),
    }
}

struct Watcher {
    tracker: AgentTracker,
    state: Arc<Mutex<EngineState>>,
    send_event: EventReceiver,
    hooks: Option<Arc<AgentHooks>>,
    visible: VisiblePanes,
    tab_names: TabNames,
    known_facts: HashMap<PaneId, PaneWatchFacts>,
    worktrees: HashMap<PaneId, TrackedWorktree>,
    panes_with_agent: HashSet<PaneId>,
    next_update: Option<Instant>,
    is_stopped: bool,
}

impl Watcher {
    fn new(tracker: AgentTracker, setup: WatchSetup) -> Self {
        Self {
            tracker,
            state: setup.state,
            send_event: setup.send_event,
            hooks: setup.hooks,
            visible: VisiblePanes::default(),
            tab_names: TabNames::new(),
            known_facts: HashMap::new(),
            worktrees: HashMap::new(),
            panes_with_agent: HashSet::new(),
            next_update: None,
            is_stopped: false,
        }
    }

    fn run(mut self, messages: &Receiver<WatchMessage>) {
        while !self.is_stopped {
            let first_message = self.wait_for_message(messages);
            first_message
                .into_iter()
                .chain(messages.try_iter())
                .for_each(|message| self.receive(message));
            self.update_when_due();
        }
    }

    fn wait_for_message(&mut self, messages: &Receiver<WatchMessage>) -> Option<WatchMessage> {
        let answer = self.next_update.map_or_else(
            || messages.recv().map_err(|_| RecvTimeoutError::Disconnected),
            |next_update| messages.recv_deadline(next_update),
        );
        self.is_stopped = answer.as_ref().err() == Some(&RecvTimeoutError::Disconnected);
        answer.ok()
    }

    fn receive(&mut self, message: WatchMessage) {
        match message {
            WatchMessage::FactsChanged => self.update_within(Duration::ZERO),
            WatchMessage::OutputArrived(pane) => self.read_soon_if_an_agent_runs_in(pane),
            WatchMessage::CommandFinished { pane, finished } => {
                self.note_finished_command(pane, finished);
            }
            WatchMessage::PaneClosed => self.update_within(TIME_FOR_A_PANE_TO_END),
            WatchMessage::VisiblePanes(visible) => {
                self.visible = visible;
                self.update_within(Duration::ZERO);
            }
            WatchMessage::TabNames(tab_names) => self.tab_names = tab_names,
            WatchMessage::Notices(request) => {
                let answer = self.tracker.answer(request);
                answer
                    .into_iter()
                    .for_each(|notice| self.send_notice(notice));
            }
            WatchMessage::UseRules(library) => {
                self.tracker.use_library(library);
                self.update_within(Duration::ZERO);
            }
            WatchMessage::Stop => self.is_stopped = true,
        }
    }

    fn note_finished_command(&mut self, pane: PaneId, finished: FinishedCommand) {
        let is_told = lock(&self.state).settings.alerts.tells_about(&finished);
        if is_told {
            self.tracker.note_finished_command(pane, finished);
        }
        self.update_within(Duration::ZERO);
    }

    fn read_soon_if_an_agent_runs_in(&mut self, pane: PaneId) {
        if self.panes_with_agent.contains(&pane) {
            self.update_within(TIME_FOR_OUTPUT_TO_SETTLE);
        }
    }

    fn update_within(&mut self, pause: Duration) {
        let wanted = Instant::now() + pause;
        let update = self.next_update.map_or(wanted, |next| next.min(wanted));
        self.next_update = Some(update);
    }

    fn update_when_due(&mut self) {
        let is_due = self
            .next_update
            .is_some_and(|next_update| next_update <= Instant::now());
        if is_due && !self.is_stopped {
            self.update();
        }
    }

    fn update(&mut self) {
        let facts = self.facts_of_open_panes();
        let local_folders = self
            .known_facts
            .iter()
            .filter_map(|(pane, facts)| Some((*pane, facts.local_folder.clone()?)))
            .collect();
        let panes = TrackingPanes {
            facts: &facts,
            local_folders: &local_folders,
        };
        let update = self.tracker.update_with_folders(panes, Moment::now());
        self.next_update = update.next_update;
        for report in update.reports {
            self.send_report(report);
        }
        self.send_worktrees(update.worktrees);
        for change in update.resumable {
            (self.send_event)(Event::Pane {
                pane: change.pane,
                event: PaneEvent::ResumableAgentChanged(change.agent),
            });
        }
        if let Some(agents) = update.background_agents {
            (self.send_event)(Event::BackgroundAgentsChanged(agents));
        }
        for notice in update.notices {
            self.send_notice(notice);
        }
        self.note_logins(update.new_logins);
    }

    fn note_logins(&self, logins: Vec<AgentLogin>) {
        let hooks = self.hooks.as_ref().filter(|_| !logins.is_empty());
        if let Some(hooks) = hooks {
            hooks.note_logins(logins);
        }
    }

    fn facts_of_open_panes(&mut self) -> Vec<PaneFacts> {
        let collected = collect_facts(&self.state);
        self.known_facts
            .retain(|pane, _| collected.asked_panes.contains(pane));
        for facts in collected.answers {
            self.known_facts.insert(facts.pane.pane, facts);
        }
        self.known_facts
            .values()
            .map(|facts| self.with_place_and_visibility(&facts.pane))
            .collect()
    }

    fn with_place_and_visibility(&self, facts: &PaneFacts) -> PaneFacts {
        let mut facts = facts.clone();
        let tab_name = self.tab_names.get(&facts.pane).cloned().unwrap_or_default();
        facts.place = tab_name.place_of(facts.place);
        facts.visibility = PaneVisibility {
            is_on_screen: self.visible.panes.contains(&facts.pane),
            is_app_in_front: self.visible.is_app_in_front,
        };
        facts
    }

    fn send_report(&mut self, changed: PaneReport) {
        let PaneReport { pane, report } = changed;
        self.panes_with_agent.remove(&pane);
        if report.is_some() {
            self.panes_with_agent.insert(pane);
        }
        (self.send_event)(Event::Pane {
            pane,
            event: PaneEvent::AgentChanged(report),
        });
    }

    fn send_worktrees(&mut self, mut worktrees: HashMap<PaneId, TrackedWorktree>) {
        self.drop_unconfirmed_worktrees(&mut worktrees);
        let before = std::mem::replace(&mut self.worktrees, worktrees);
        for pane in before
            .keys()
            .filter(|pane| !self.worktrees.contains_key(pane))
        {
            self.send_worktree(*pane, None);
        }
        for (pane, place) in self
            .worktrees
            .iter()
            .filter(|(pane, place)| before.get(pane) != Some(place))
        {
            self.send_worktree(*pane, Some(place.place.clone()));
        }
    }

    fn drop_unconfirmed_worktrees(&self, worktrees: &mut HashMap<PaneId, TrackedWorktree>) {
        let has_new_place = worktrees
            .iter()
            .any(|(pane, place)| self.worktrees.get(pane) != Some(place));
        if !has_new_place {
            return;
        }
        let fresh = collect_facts(&self.state);
        worktrees.retain(|pane, place| {
            let is_known = self.worktrees.get(pane) == Some(place);
            is_known || self.can_publish_worktree(*pane, &fresh.answers)
        });
    }

    fn can_publish_worktree(&self, pane: PaneId, fresh: &[PaneWatchFacts]) -> bool {
        self.still_has_same_shell(pane, fresh) && self.tracker.worktree_is_current(pane)
    }

    fn still_has_same_shell(&self, pane: PaneId, fresh: &[PaneWatchFacts]) -> bool {
        let Some(before) = self.known_facts.get(&pane) else {
            return false;
        };
        fresh
            .iter()
            .filter(|facts| facts.pane.pane == pane)
            .any(|now| {
                let same_place = now.local_folder == before.local_folder;
                let same_command =
                    now.pane.command.running_since == before.pane.command.running_since;
                let same_foreground =
                    now.pane.processes.foreground_group == before.pane.processes.foreground_group;
                same_place && same_command && same_foreground
            })
    }

    fn send_worktree(&self, pane: PaneId, place: Option<AgentWorktree>) {
        (self.send_event)(Event::Pane {
            pane,
            event: PaneEvent::AgentWorktreeChanged(place),
        });
    }

    fn send_notice(&self, notice: NoticeEvent) {
        (self.send_event)(Event::Notice(notice));
    }
}
