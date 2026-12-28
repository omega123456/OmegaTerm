use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use omegaterm_engine::contract::activity::PaneActivity;
use omegaterm_engine::contract::agents::{AgentReport, AgentStatus, Percentage, Progress};
use omegaterm_engine::contract::events::{AgentWorktree, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::remote::{LoginNotice, ServerName, ServerSplit, ShownFolder};
use omegaterm_engine::contract::shells::{CommandLineKind, PaneLaunch, ShellId};
use omegaterm_engine::contract::snapshot::PaneSnapshot;
use omegaterm_engine::contract::worktrees::{RepositoryPlace, name_matches_branch};
use omegaterm_engine::project::{HOME_MARK, ProjectFacts};
use omegaterm_engine::workspace::closing::PaneWork;

use crate::window::shell_letters::letters_of;

use super::whereabouts::Whereabouts;
use super::worktrees::shown::ShownWorktree;

pub const PART_SEPARATOR: &str = " · ";

#[derive(Clone, Debug)]
pub struct PaneState {
    pub shell: ShellId,
    pub folder: PathBuf,
    pub project: Option<String>,
    pub repository: Option<RepositoryPlace>,
    pub branch: Option<String>,
    pub server: Option<ServerName>,
    pub server_split: Option<ServerSplit>,
    pub login_notice: Option<LoginNotice>,
    pub shown_folder: Option<ShownFolder>,
    pub command_line: CommandLineKind,
    pub activity: PaneActivity,
    pub agent: Option<AgentReport>,
    pub agent_worktree: Option<AgentWorktree>,
    pub start_problem: Option<String>,
    program_title: Option<String>,
    progress: Option<Progress>,
    screen: Option<Arc<PaneSnapshot>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PaneTitle {
    Project(String),
    Worktree(String),
    Name(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PaneText {
    pub title: PaneTitle,
    pub quiet: Option<String>,
    pub branch: Option<String>,
}

impl PaneTitle {
    pub const fn text(&self) -> &String {
        match self {
            Self::Project(text) | Self::Worktree(text) | Self::Name(text) => text,
        }
    }
}

impl PaneState {
    pub fn starting(launch: &PaneLaunch, home: &Path) -> Self {
        Self {
            project: ProjectFacts::expected_at_start(launch, home).project,
            shell: launch.shell.clone(),
            folder: launch.folder.clone(),
            repository: None,
            branch: None,
            server: None,
            server_split: None,
            login_notice: None,
            shown_folder: None,
            command_line: launch.shell.command_line(),
            activity: PaneActivity::default(),
            agent: None,
            agent_worktree: None,
            start_problem: None,
            program_title: None,
            progress: None,
            screen: None,
        }
    }

    pub fn receive(&mut self, event: &PaneEvent) {
        match event {
            PaneEvent::TitleChanged(title) => {
                self.program_title = Some(title.clone()).filter(|title| !title.is_empty());
            }
            PaneEvent::FolderChanged(folder) => self.folder.clone_from(folder),
            PaneEvent::ProjectChanged(project) => self.project.clone_from(project),
            PaneEvent::RepositoryChanged(repository) => self.repository.clone_from(repository),
            PaneEvent::BranchChanged(branch) => self.branch.clone_from(branch),
            PaneEvent::ServerChanged(server) => {
                self.server.clone_from(server);
                self.agent_worktree = None;
            }
            PaneEvent::ServerSplitChanged(split) => self.server_split.clone_from(split),
            PaneEvent::LoginNoticeChanged(notice) => self.login_notice.clone_from(notice),
            PaneEvent::ShownFolderChanged(folder) => self.shown_folder.clone_from(folder),
            PaneEvent::CommandLineChanged(command_line) => self.command_line = *command_line,
            PaneEvent::ActivityChanged(activity) => self.use_activity(activity),
            PaneEvent::ProgressChanged(progress) => self.progress.clone_from(progress),
            PaneEvent::AgentChanged(agent) => self.use_agent(agent.as_ref()),
            PaneEvent::AgentWorktreeChanged(worktree) => self.agent_worktree.clone_from(worktree),
            PaneEvent::CommandFinished(_) => self.agent_worktree = None,
            PaneEvent::ScreenChanged(screen) => self.screen = Some(Arc::clone(screen)),
            PaneEvent::BellRang
            | PaneEvent::SelectionCopied(_)
            | PaneEvent::LinkFound(_)
            | PaneEvent::RepositoryRefused(_)
            | PaneEvent::ResumableAgentChanged(_)
            | PaneEvent::Closed => {}
        }
    }

    fn use_activity(&mut self, activity: &PaneActivity) {
        let earlier = self.command_started();
        self.activity = activity.clone();
        if earlier != self.command_started() {
            self.agent_worktree = None;
        }
    }

    fn use_agent(&mut self, agent: Option<&AgentReport>) {
        let earlier = self.agent.as_ref().map(|report| &report.agent.id);
        let current = agent.map(|report| &report.agent.id);
        if current != earlier {
            self.agent_worktree = None;
        }
        self.agent = agent.cloned();
    }

    pub const fn has_agent(&self) -> bool {
        self.agent.is_some()
    }

    pub fn pastes_images_with_alt_v_on_windows(&self) -> bool {
        self.agent
            .as_ref()
            .is_some_and(|report| report.agent.pastes_images_with_alt_v_on_windows)
    }

    pub const fn screen(&self) -> Option<&Arc<PaneSnapshot>> {
        self.screen.as_ref()
    }

    pub fn events_for_a_new_view(&self) -> Vec<PaneEvent> {
        let screen = self.screen.clone().map(PaneEvent::ScreenChanged);
        let activity = PaneEvent::ActivityChanged(self.activity.clone());
        [activity].into_iter().chain(screen).collect()
    }

    pub const fn work(&self, pane: PaneId) -> PaneWork<'_> {
        PaneWork {
            pane,
            activity: &self.activity,
            agent: self.agent.as_ref(),
        }
    }

    pub fn status(&self) -> AgentStatus {
        if let Some(agent) = &self.agent {
            return agent.status;
        }
        if self.activity.is_running() {
            return AgentStatus::Working;
        }
        AgentStatus::Idle
    }

    pub fn title(&self) -> String {
        self.agent_name()
            .or_else(|| self.title_on_a_server())
            .or_else(|| self.running_program())
            .unwrap_or_else(|| self.shell.label())
    }

    pub fn spoken_title(&self) -> String {
        if self.has_server_in_title() {
            return format!("Server {}", self.title());
        }
        self.title()
    }

    pub fn spoken_place_beside_title(&self) -> Option<String> {
        let title_tells_the_place = self.has_server_in_title() || self.is_idle_off_a_server();
        (!title_tells_the_place).then(|| Whereabouts::of(self).full_name())
    }

    pub const fn has_server_in_title(&self) -> bool {
        self.server.is_some() && !self.has_agent()
    }

    pub fn text_in_a_row(&self) -> PaneText {
        if let Some(agent) = self.agent_name() {
            return PaneText {
                title: self.place_or(agent),
                quiet: Some(Whereabouts::of(self).short_name()),
                branch: None,
            };
        }
        if self.is_idle_off_a_server() {
            return PaneText {
                title: self.place_or(self.shell.label()),
                quiet: None,
                branch: None,
            };
        }
        PaneText {
            title: PaneTitle::Name(self.title()),
            quiet: self
                .displayed_worktree()
                .or(self.displayed_project())
                .cloned(),
            branch: None,
        }
    }

    pub fn text_in_a_header(&self) -> PaneText {
        if self.is_named_by_its_picture() {
            return PaneText {
                title: self.place_or(self.shell.label()),
                quiet: self.shown_worktree().map(|worktree| worktree.project),
                branch: self.branch_beside_the_worktree(),
            };
        }
        PaneText {
            title: PaneTitle::Name(self.title()),
            quiet: self.quiet_text_in_a_header(),
            branch: self.branch_beside_the_worktree(),
        }
    }

    fn branch_beside_the_worktree(&self) -> Option<String> {
        if self.agent_is_in_another_checkout() {
            return None;
        }
        let is_told_by_the_worktree = |branch: &String| {
            self.displayed_worktree()
                .is_some_and(|name| name_matches_branch(name, branch))
        };
        self.branch
            .clone()
            .filter(|branch| !is_told_by_the_worktree(branch))
    }

    fn place_or(&self, name: String) -> PaneTitle {
        if let Some(worktree) = self.displayed_worktree() {
            return PaneTitle::Worktree(worktree.clone());
        }
        self.displayed_project()
            .cloned()
            .map_or(PaneTitle::Name(name), PaneTitle::Project)
    }

    fn quiet_text_in_a_header(&self) -> Option<String> {
        let place_of_agent = Some(Whereabouts::of(self))
            .filter(|whereabouts| self.has_agent() && whereabouts.is_elsewhere())
            .map(|whereabouts| whereabouts.short_name());
        let parts: Vec<String> = place_of_agent
            .into_iter()
            .chain(self.displayed_worktree().cloned())
            .chain(self.displayed_project().cloned())
            .collect();
        (!parts.is_empty()).then(|| parts.join(PART_SEPARATOR))
    }

    fn is_named_by_its_picture(&self) -> bool {
        self.is_idle_off_a_server() && letters_of(&self.shell) == self.shell.label()
    }

    pub fn is_idle_off_a_server(&self) -> bool {
        self.agent.is_none() && self.server.is_none() && self.running_program().is_none()
    }

    fn title_on_a_server(&self) -> Option<String> {
        let server = self.server.as_ref()?;
        let Some(program) = self.running_program() else {
            return Some(server.to_string());
        };
        Some(format!("{server}: {program}"))
    }

    pub fn name_for_a_tab(&self) -> String {
        let Some(server) = &self.server else {
            return self
                .worktree()
                .or(self.project.as_ref())
                .cloned()
                .unwrap_or_else(|| self.shell.label());
        };
        let project = self
            .project
            .as_ref()
            .filter(|project| *project != HOME_MARK);
        [Some(server.to_string()), project.cloned()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(PART_SEPARATOR)
    }

    pub fn worktree(&self) -> Option<&String> {
        self.repository.as_ref()?.worktree.as_ref()
    }

    fn displayed_repository(&self) -> Option<&RepositoryPlace> {
        match &self.agent_worktree {
            Some(place) => place.repository.as_ref(),
            None => self.repository.as_ref(),
        }
    }

    fn displayed_worktree(&self) -> Option<&String> {
        self.displayed_repository()?.worktree.as_ref()
    }

    pub fn is_agent_without_place(&self) -> bool {
        let names = self.agent_worktree.as_ref().zip(self.agent.as_ref());
        names.is_some_and(|(place, report)| {
            place.repository.is_none() && place.name == report.agent.name
        })
    }

    fn displayed_project(&self) -> Option<&String> {
        if self.is_agent_without_place() {
            return None;
        }
        let Some(place) = &self.agent_worktree else {
            return self.project.as_ref();
        };
        Some(
            place
                .repository
                .as_ref()
                .map_or(&place.name, |repository| &repository.project),
        )
    }

    pub fn shown_worktree(&self) -> Option<ShownWorktree> {
        ShownWorktree::of(self.displayed_repository()?)
    }

    fn agent_is_in_another_checkout(&self) -> bool {
        let Some(agent) = &self.agent_worktree else {
            return false;
        };
        let repositories = agent.repository.as_ref().zip(self.repository.as_ref());
        repositories.is_none_or(|(agent, shell)| agent.folder != shell.folder)
    }

    pub fn shell_worktree_beside_agent(&self) -> Option<&str> {
        if !self.agent_is_in_another_checkout() {
            return None;
        }
        self.worktree().map(String::as_str)
    }

    pub fn spoken_project(&self) -> Option<String> {
        self.shown_worktree()
            .map(|worktree| worktree.spoken())
            .or_else(|| self.displayed_project().cloned())
    }

    fn agent_name(&self) -> Option<String> {
        self.agent.as_ref().map(|agent| agent.agent.name.clone())
    }

    pub fn running_program(&self) -> Option<String> {
        let PaneActivity::Running(command) = &self.activity else {
            return None;
        };
        command
            .text
            .as_deref()
            .and_then(first_line_with_text)
            .map(String::from)
            .or_else(|| self.program_title.clone())
    }

    pub fn percentage(&self) -> Option<Percentage> {
        if self.status() != AgentStatus::Working {
            return None;
        }
        if let Some(agent) = &self.agent {
            return agent.percentage;
        }
        self.progress
            .as_ref()
            .and_then(|progress| progress.percentage)
    }

    pub fn status_since(&self) -> Option<Instant> {
        if self.status() == AgentStatus::Idle {
            return None;
        }
        if let Some(agent) = &self.agent {
            return Some(agent.status_since);
        }
        self.command_started()
    }

    fn command_started(&self) -> Option<Instant> {
        match &self.activity {
            PaneActivity::Running(command) => Some(command.started),
            PaneActivity::Starting | PaneActivity::WaitingForCommand | PaneActivity::Ended(_) => {
                None
            }
        }
    }

    pub fn place(&self, home: &Path) -> String {
        [Some(self.short_folder(home)), self.branch.clone()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(PART_SEPARATOR)
    }

    pub fn searched_texts(&self, home: &Path) -> Vec<String> {
        let server = self.server.as_ref().map(ToString::to_string);
        let server_or_shell = server.unwrap_or_else(|| self.shell.label());
        [self.title(), self.place(home), server_or_shell]
            .into_iter()
            .chain(self.project.clone())
            .chain(self.worktree().cloned())
            .chain(self.agent_worktree.as_ref().map(|place| place.name.clone()))
            .collect()
    }

    pub fn short_folder(&self, home: &Path) -> String {
        self.shown_folder.as_ref().map_or_else(
            || short_folder(&self.folder, home),
            |folder| folder.to_string(),
        )
    }

    pub const fn has_no_command_line(&self) -> bool {
        matches!(self.command_line, CommandLineKind::Plain)
    }
}

pub(super) fn first_line_with_text(text: &str) -> Option<&str> {
    text.lines().map(str::trim).find(|line| !line.is_empty())
}

pub fn short_folder(folder: &Path, home: &Path) -> String {
    let Ok(below_home) = folder.strip_prefix(home) else {
        return folder.display().to_string();
    };
    if below_home.as_os_str().is_empty() {
        return HOME_MARK.into();
    }
    Path::new(HOME_MARK).join(below_home).display().to_string()
}
