use std::sync::Arc;

use gpui::Context;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::OwnColours;
use omegaterm_engine::contract::problems::Problem;
use omegaterm_engine::contract::remembered_state::RememberRequest;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::ShellDescription;
use omegaterm_engine::settings::shortcuts::Shortcuts;

use crate::appearance::{Appearance, SystemLook};

use super::events::{ApplicationEvent, ReceivedPaneEvent};
use super::first_start::CopiedHistory;
use super::questions::ClosingTarget;
use super::spoken::CommandResult;
use super::state::Application;

const COPIED_NOTE: &str = "Copied";

struct PaneFolder {
    pane: PaneId,
    folder: std::path::PathBuf,
}

const fn can_change_worktree(event: &PaneEvent) -> bool {
    matches!(
        event,
        PaneEvent::ActivityChanged(_)
            | PaneEvent::AgentChanged(_)
            | PaneEvent::BranchChanged(_)
            | PaneEvent::CommandFinished(_)
            | PaneEvent::FolderChanged(_)
            | PaneEvent::RepositoryChanged(_)
            | PaneEvent::ServerChanged(_)
    )
}

impl Application {
    pub fn receive_all(&mut self, events: Vec<Event>, cx: &mut Context<Self>) {
        for event in events {
            self.receive(event, cx);
        }
    }

    pub fn receive(&mut self, event: Event, cx: &mut Context<Self>) {
        let is_only_waiting_for_the_end =
            self.departure.is_some() && event != Event::AllPanesStopped;
        if is_only_waiting_for_the_end {
            return;
        }
        match event {
            Event::Pane { pane, event } => {
                self.receive_from_pane(ReceivedPaneEvent { pane, event }, cx)
            }
            Event::AllPanesStopped => self.finish_quitting(cx),
            Event::ShellsFound(shells) => self.use_installed_shells(shells, cx),
            Event::HistoryImported { entries } => {
                self.request(Request::Remember(RememberRequest::HistoryImported));
                self.prepare_first_start_tips(CopiedHistory { entries }, cx);
            }
            Event::Notice(notice) => self.receive_notice(notice, cx),
            Event::SettingsChanged(settings) => self.use_settings(settings, cx),
            Event::RememberedStateChanged(remembered) => {
                self.remembered = remembered;
                cx.notify();
            }
            Event::SettingsProblemsChanged(problems) => {
                self.settings_problems = problems;
                cx.notify();
            }
            Event::OwnColoursRestored(own_colours) => self.use_own_colours(own_colours, cx),
            Event::NextUndoChanged(next_undo) => {
                self.next_undo = next_undo;
                cx.notify();
            }
            Event::AgentHooksChanged(hooks) => {
                self.agent_hooks = hooks;
                cx.notify();
            }
            Event::ProblemFound(problem) => self.receive_problem(problem, cx),
            Event::LayoutsChanged(layouts) => self.use_saved_layouts(layouts, cx),
            Event::SnapshotsChanged(snapshots) => self.use_snapshots(snapshots, cx),
            Event::BackgroundAgentsChanged(agents) => {
                self.receive_background_agents(agents, cx);
            }
            Event::Worktrees(event) => self.receive_from_worktrees(event, cx),
            Event::WorktreeListAnswer { round, answer } if self.is_reading_worktree_list(round) => {
                self.receive_worktree_list_answer(answer, cx);
            }
            Event::WorktreeListAnswer { .. } => {}
            Event::ProjectCommands(event) => self.receive_project_commands(event, cx),
        }
    }

    fn receive_from_pane(&mut self, received: ReceivedPaneEvent, cx: &mut Context<Self>) {
        let ReceivedPaneEvent { pane, event } = received;
        if can_change_worktree(&event) {
            self.invalidate_worktree_count(pane);
        }
        let Some(state) = self.panes.get_mut(&pane) else {
            return;
        };
        state.receive(&event);
        match &event {
            PaneEvent::FolderChanged(folder) => {
                self.follow_pane_folder(
                    PaneFolder {
                        pane,
                        folder: folder.clone(),
                    },
                    cx,
                );
            }
            PaneEvent::ProjectChanged(_)
            | PaneEvent::RepositoryChanged(_)
            | PaneEvent::ServerChanged(_) => {
                self.change_workspace(self.workspace.clone(), cx);
            }
            PaneEvent::SelectionCopied(_) => self.show_note(COPIED_NOTE, cx),
            PaneEvent::CommandFinished(finished) => {
                self.say_result(&CommandResult { pane, finished }, cx);
            }
            PaneEvent::AgentChanged(_) => {
                self.offer_notifications_when_useful(cx);
                cx.notify();
            }
            PaneEvent::ResumableAgentChanged(agent) => {
                let next = self.workspace.with_pane_agent(pane, agent.clone());
                self.change_workspace(next, cx);
            }
            PaneEvent::Closed => self.close_ended_pane(pane, cx),
            PaneEvent::RepositoryRefused(Some(refused)) => {
                self.note_refused_repository(refused, cx);
            }
            PaneEvent::ScreenChanged(_)
            | PaneEvent::LinkFound(_)
            | PaneEvent::BellRang
            | PaneEvent::RepositoryRefused(None) => {}
            PaneEvent::LoginNoticeChanged(_) => self.say_login_notice(pane, cx),
            PaneEvent::TitleChanged(_)
            | PaneEvent::BranchChanged(_)
            | PaneEvent::ActivityChanged(_)
            | PaneEvent::ProgressChanged(_)
            | PaneEvent::ShownFolderChanged(_)
            | PaneEvent::ServerSplitChanged(_)
            | PaneEvent::CommandLineChanged(_)
            | PaneEvent::AgentWorktreeChanged(_) => cx.notify(),
        }
        cx.emit(ApplicationEvent::PaneChanged(ReceivedPaneEvent {
            pane,
            event,
        }));
    }

    fn follow_pane_folder(&mut self, changed: PaneFolder, cx: &mut Context<Self>) {
        let next = self
            .workspace
            .with_pane_folder(changed.pane, changed.folder);
        self.change_workspace(next, cx);
        self.follow_pane_change_for_project_commands(changed.pane, cx);
    }

    fn close_ended_pane(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        let has_started = self
            .panes
            .get(&pane)
            .is_some_and(|state| state.start_problem.is_none());
        if has_started {
            self.close_now(ClosingTarget::Pane(pane), cx);
        }
        self.follow_pane_change_for_project_commands(pane, cx);
    }

    fn use_installed_shells(&mut self, shells: Vec<ShellDescription>, cx: &mut Context<Self>) {
        self.shells = self.shells.clone().with_installed(shells);
        self.use_default_shell(cx);
    }

    fn use_default_shell(&mut self, cx: &mut Context<Self>) {
        let next = self.workspace.with_default_shell(self.shells.usable());
        self.change_workspace(next, cx);
    }

    fn use_settings(&mut self, settings: Arc<Settings>, cx: &mut Context<Self>) {
        let wanted_shell = settings.general.default_shell(self.platform).clone();
        self.shells = self.shells.clone().with_wanted(wanted_shell);
        self.shortcuts = Shortcuts::on(self.platform, &settings);
        self.settings = settings;
        self.use_default_shell(cx);
        self.refresh_appearance(cx);
    }

    pub fn use_system_look(&mut self, look: SystemLook, cx: &mut Context<Self>) {
        if self.system_look != look {
            self.system_look = look;
            self.refresh_appearance(cx);
        }
    }

    fn refresh_appearance(&mut self, cx: &mut Context<Self>) {
        self.appearance = Appearance::new(&self.settings, self.system_look);
        cx.emit(ApplicationEvent::AppearanceChanged);
        cx.notify();
    }

    fn use_own_colours(&mut self, own_colours: OwnColours, cx: &mut Context<Self>) {
        self.change_workspace(self.workspace.with_own_colours(own_colours), cx);
    }

    fn receive_problem(&mut self, problem: Problem, cx: &mut Context<Self>) {
        match problem {
            Problem::ShellNotStarted { pane, reason } => {
                self.note_start_problem(pane, reason);
                cx.notify();
            }
            Problem::HistoryNotImported { reason } => {
                log::warn!("the history was not copied in: {reason}");
                self.prepare_first_start_tips(CopiedHistory::NONE, cx);
            }
            Problem::DamagedLayoutKept { kept_as } => {
                let name = kept_as.file_name().unwrap_or_default().display();
                self.show_note(
                    format!("The saved layout can't be read. It is kept as {name}."),
                    cx,
                );
            }
            Problem::SettingsNotSaved { reason } => {
                self.show_note(format!("The setting wasn't saved: {reason}"), cx);
            }
            Problem::LayoutNotSaved { reason } => {
                self.show_note(format!("The layout wasn't saved: {reason}"), cx);
            }
            Problem::DamagedStoredLayoutKept { kept_as } => {
                let name = kept_as.file_name().unwrap_or_default().display();
                self.show_note(
                    format!("A stored layout can't be read. It is kept as {name}."),
                    cx,
                );
            }
            Problem::SavedLayoutNotChanged { reason } => {
                self.show_note(format!("The saved layout wasn't changed: {reason}"), cx);
            }
            Problem::SnapshotNotKept { reason } => {
                self.show_note(format!("The snapshot wasn't kept: {reason}"), cx);
            }
            Problem::AgentNotOpened { pane } => self.take_back_unopened_agent(pane, cx),
            Problem::AgentHookNotChanged { reason } => {
                self.show_note(format!("The hook wasn't changed: {reason}"), cx);
            }
        }
    }

    fn note_start_problem(&mut self, pane: PaneId, reason: String) {
        if let Some(state) = self.panes.get_mut(&pane) {
            state.start_problem = Some(reason);
        }
    }
}
