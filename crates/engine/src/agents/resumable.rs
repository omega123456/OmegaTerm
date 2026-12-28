use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use super::background::BackgroundAgents;
use super::background::shown::Viewer;
use super::catalogue::Catalogue;
use super::command_words::{CommandSyntax, parts_of};
use super::conversations::hook_reports::HookReports;
use super::conversations::{
    AgentProgram, ConversationSource, KnownConversation, OwnRecords, is_usable,
};
use super::launcher::{Launcher, TypedCommand};
use super::login::Login;
use super::program_family::ProgramFamily;
use super::resume_rules::ResumeRules;
use super::session_view::{SessionView, ViewSight, ViewedFolder};
use super::tracked_pane::{FoundAgent, Search};
use super::tracker::TrackedWorktree;
use crate::contract::agents::{AgentDescription, AgentId, PaneFacts};
use crate::contract::background_agents::BackgroundAgentId;
use crate::contract::events::AgentWorktree;
use crate::contract::layout::PaneAgent;

pub struct ConversationPlaces {
    pub home: PathBuf,
    pub reports: PathBuf,
}

pub struct ResumableAgents {
    catalogue: Arc<Catalogue>,
    home: PathBuf,
    own_records: OwnRecords,
    hook_reports: HookReports,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AgentLogin {
    pub agent: AgentId,
    pub login: Login,
}

impl AgentLogin {
    pub fn in_folder(agent: &AgentId, folder: PathBuf) -> Self {
        Self {
            agent: agent.clone(),
            login: Login {
                folder,
                is_default: false,
            },
        }
    }
}

#[derive(Debug)]
struct AgentStart {
    agent: Arc<AgentDescription>,
    program: u32,
    program_started: u64,
    command_started: Option<Instant>,
    login: Option<Login>,
    launcher: Option<String>,
    named_conversation: Option<String>,
    place: StartPlace,
    is_written_here: bool,
    view: SessionView,
}

impl AgentStart {
    const fn is_view(&self) -> bool {
        self.place.background_session.is_some()
    }
}

#[derive(Clone, Debug, Default)]
struct StartPlace {
    login_folder: Option<PathBuf>,
    background_session: Option<String>,
}

impl ResumableAgents {
    pub fn new(catalogue: Arc<Catalogue>, places: ConversationPlaces) -> Self {
        Self {
            catalogue,
            home: places.home,
            own_records: OwnRecords,
            hook_reports: HookReports::in_folder(places.reports),
        }
    }

    fn start_of(&self, found: &FoundAgent, search: &Search<'_>) -> Option<AgentStart> {
        let rules = self.catalogue.resume_rules(&found.agent.id)?;
        let program = found.program();
        let login = search
            .programs
            .variables_of(program.id)
            .map(|variables| rules.login.login_with(&variables, &self.home));
        let own_start = OwnStart {
            found,
            search,
            rules,
        };
        let chosen_here = login
            .as_ref()
            .and_then(|login| self.start_chosen_in_omegaterm(&own_start, login));
        if chosen_here.is_some() {
            return chosen_here;
        }
        let typed = typed_command(search.facts).filter(|_| {
            ProgramFamily::of(search.running, search.facts.processes.shell)
                .is_started_by_shell(program)
        });
        let launcher = typed.map_or(Launcher::Unclear, |typed| {
            self.catalogue.launcher_in(&found.agent.id, typed)
        });
        Some(AgentStart {
            agent: Arc::clone(&found.agent),
            program: program.id,
            program_started: program.started,
            command_started: search.facts.command.running_since,
            launcher: match launcher {
                Launcher::Command(command) => Some(command),
                Launcher::NotRemembered => None,
                Launcher::Unclear => self.usual_launcher(&found.agent.id, login.as_ref()),
            },
            login,
            named_conversation: typed.and_then(|typed| conversation_named_in(typed, rules)),
            place: StartPlace::default(),
            is_written_here: false,
            view: SessionView::default(),
        })
    }

    fn start_chosen_in_omegaterm(
        &self,
        own_start: &OwnStart<'_>,
        login: &Login,
    ) -> Option<AgentStart> {
        let OwnStart {
            found,
            search,
            rules,
        } = own_start;
        let program = found.program();
        let agent = PaneAgent {
            agent: found.agent.id.clone(),
            launcher: self.catalogue.program_to_resume(&found.agent.id)?,
            conversation: rules
                .conversation_named_in(&program.arguments)
                .filter(|conversation| is_usable(conversation)),
            login_folder: login.own_folder(),
            background_session: self
                .catalogue
                .background_rules(&found.agent.id)
                .and_then(|rules| rules.session_attached_with(&program.arguments)),
        };
        let is_written_here = self.is_written_here(&agent, search.facts);
        let has_own_login = agent.login_folder.is_some();
        let is_chosen_here =
            agent.background_session.is_some() || (has_own_login && is_written_here);
        is_chosen_here.then(|| AgentStart {
            agent: Arc::clone(&found.agent),
            program: program.id,
            program_started: program.started,
            command_started: search.facts.command.running_since,
            login: Some(login.clone()),
            launcher: Some(agent.launcher),
            named_conversation: agent.conversation,
            place: StartPlace {
                login_folder: agent.login_folder,
                background_session: agent.background_session,
            },
            is_written_here,
            view: SessionView::default(),
        })
    }

    fn has_left_first_session(&self, found: &FoundAgent, start: &AgentStart) -> bool {
        let arguments = &found.program().arguments;
        if !start.is_view() || arguments.is_empty() {
            return false;
        }
        let rules = self.catalogue.background_rules(&found.agent.id);
        let attached = rules.and_then(|rules| rules.session_attached_with(arguments));
        attached != start.place.background_session
    }

    fn is_written_here(&self, agent: &PaneAgent, facts: &PaneFacts) -> bool {
        let shell = facts.shell.as_ref();
        let own_command = shell.and_then(|shell| self.catalogue.command_to_start(agent, shell));
        own_command.is_some() && own_command == facts.command.text
    }

    fn usual_launcher(&self, agent: &AgentId, login: Option<&Login>) -> Option<String> {
        login
            .filter(|login| login.is_default)
            .and_then(|_| self.catalogue.program_to_resume(agent))
    }

    fn agent_now(&self, found: &FoundAgent, start: &AgentStart) -> Option<PaneAgent> {
        let launcher = start.launcher.clone()?;
        let source = self.source_for(&found.agent.id);
        let known = found
            .programs()
            .map(|program| {
                source.conversation_of(AgentProgram {
                    agent: &found.agent.id,
                    program,
                    login: start.login.as_ref(),
                })
            })
            .find(|known| *known != KnownConversation::NothingRecorded);
        let conversation = match known {
            Some(KnownConversation::Used(conversation)) => Some(conversation),
            Some(KnownConversation::NotUsedYet) => None,
            Some(KnownConversation::NothingRecorded) | None => start.named_conversation.clone(),
        };
        Some(PaneAgent {
            agent: found.agent.id.clone(),
            launcher,
            conversation,
            login_folder: start.place.login_folder.clone(),
            background_session: start.place.background_session.clone(),
        })
    }

    fn source_for(&self, agent: &AgentId) -> &dyn ConversationSource {
        let keeps_own_records = self
            .catalogue
            .resume_rules(agent)
            .is_some_and(|rules| rules.keeps_own_records);
        if keeps_own_records {
            return &self.own_records;
        }
        &self.hook_reports
    }
}

struct OwnStart<'pass> {
    found: &'pass FoundAgent,
    search: &'pass Search<'pass>,
    rules: &'pass ResumeRules,
}

fn typed_command(facts: &PaneFacts) -> Option<TypedCommand<'_>> {
    Some(TypedCommand {
        text: facts.command.text.as_deref()?,
        syntax: CommandSyntax::of(facts.shell.as_ref()?),
    })
}

fn conversation_named_in(typed: TypedCommand<'_>, rules: &ResumeRules) -> Option<String> {
    let parts = parts_of(typed.text, typed.syntax)?;
    let words: Vec<String> = parts
        .last()?
        .words
        .iter()
        .map(|word| word.meaning.clone())
        .collect();
    rules
        .conversation_named_in(&words)
        .filter(|conversation| is_usable(conversation))
}

#[derive(Debug)]
struct SeenAgent {
    started: PaneAgent,
    shown: Option<PaneAgent>,
}

impl SeenAgent {
    fn seen_through(view: &SessionView, started: PaneAgent) -> Self {
        Self {
            shown: view.agent_shown(&started),
            started,
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct ResumableMemory {
    start: Option<AgentStart>,
    agent: Option<SeenAgent>,
    has_run_something: bool,
    last_report: Option<ResumableReport>,
    conversations: HashSet<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct ResumableReport {
    pub(super) agent: Option<PaneAgent>,
}

impl ResumableReport {
    fn conversation_with(&self, session: &BackgroundAgentId) -> Option<String> {
        let agent = self.agent.as_ref()?;
        let is_same = agent.background_agent().as_ref() == Some(session);
        agent.conversation.clone().filter(|_| is_same)
    }
}

impl ResumableMemory {
    pub(super) fn check_command(&mut self, facts: &PaneFacts) {
        let running_since = facts.command.running_since;
        self.has_run_something |= running_since.is_some();
        let belongs_to_earlier_command = self
            .start
            .as_ref()
            .is_some_and(|start| start.command_started != running_since);
        if belongs_to_earlier_command {
            self.start = None;
            self.agent = None;
        }
    }

    pub(super) fn check_agent(&mut self, sight: &AgentSight<'_>) -> Option<AgentLogin> {
        let agents = sight.agents?;
        let found = sight.found?;
        let is_new = self
            .start
            .as_ref()
            .is_none_or(|start| start.program != found.program().id);
        if is_new {
            self.start = agents.start_of(found, &sight.search);
        }
        let start = self.start.as_mut()?;
        if agents.has_left_first_session(found, start) {
            start.view.leave_first_session();
        }
        self.agent = agents
            .agent_now(found, start)
            .map(|started| SeenAgent::seen_through(&start.view, started));
        let login = start.login.clone().filter(|_| is_new)?;
        Some(AgentLogin {
            agent: found.agent.id.clone(),
            login,
        })
    }

    pub(super) fn follow_view(&mut self, background: &mut BackgroundAgents, sight: ViewSight<'_>) {
        let (Some(start), Some(agent)) = (&mut self.start, &mut self.agent) else {
            return;
        };
        let Some(opened_for) = agent.started.background_agent() else {
            return;
        };
        let viewer = Viewer {
            opened_for: &opened_for,
            title: sight.title,
        };
        start.view.follow(background, viewer);
        if start.is_written_here {
            start.view.compare_with_shell(sight.shell_folder);
        }
        agent.shown = start.view.agent_shown(&agent.started);
    }

    pub(super) fn is_view(&self) -> bool {
        self.start.as_ref().is_some_and(AgentStart::is_view)
    }

    pub(super) fn viewed_folder(&self, shell_folder: &Path) -> ViewedFolder {
        self.start
            .as_ref()
            .filter(|start| start.is_view())
            .map_or(ViewedFolder::OfTheShell, |start| {
                start.view.folder_beside(shell_folder)
            })
    }

    pub(super) fn agent_without_place(&self) -> Option<AgentWorktree> {
        let start = self.start.as_ref()?;
        Some(AgentWorktree {
            name: start.agent.name.clone(),
            repository: None,
        })
    }

    pub(super) fn tracked_at(&self, place: AgentWorktree) -> Option<TrackedWorktree> {
        let start = self.start.as_ref()?;
        Some(TrackedWorktree {
            place,
            program: start.program,
            program_started: start.program_started,
            command_started: start.command_started,
        })
    }

    pub(super) fn learn_conversation(&mut self, background: &BackgroundAgents) {
        let session = self.agent().and_then(PaneAgent::background_agent);
        let agent = self.agent.as_mut().and_then(|agent| agent.shown.as_mut());
        if let (Some(agent), Some(session)) = (agent, session) {
            let running = background.conversation_of(&session).map(str::to_owned);
            let earlier = self
                .last_report
                .as_ref()
                .and_then(|report| report.conversation_with(&session));
            agent.conversation = running.or(earlier);
        }
        let conversation = self.agent().and_then(|agent| agent.conversation.clone());
        self.conversations.extend(conversation);
    }

    pub(super) fn agent(&self) -> Option<&PaneAgent> {
        self.agent.as_ref()?.shown.as_ref()
    }

    pub(super) const fn conversations(&self) -> &HashSet<String> {
        &self.conversations
    }

    pub(super) fn new_report(&mut self, facts: &PaneFacts) -> Option<ResumableReport> {
        let has_ended = self.has_run_something && facts.command.running_since.is_none();
        let is_known = self.start.is_some() || has_ended;
        let report = ResumableReport {
            agent: self.agent().cloned(),
        };
        let is_news = is_known && self.last_report.as_ref() != Some(&report);
        if !is_news {
            return None;
        }
        self.last_report = Some(report.clone());
        Some(report)
    }
}

pub(super) struct AgentSight<'pass> {
    pub(super) agents: Option<&'pass ResumableAgents>,
    pub(super) found: Option<&'pass FoundAgent>,
    pub(super) search: Search<'pass>,
}
