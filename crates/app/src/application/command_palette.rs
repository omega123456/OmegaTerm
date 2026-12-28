use std::path::PathBuf;

use gpui::Context;
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::project_commands::ProjectCommand;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::actions::{PaneShortcut, run_in_pane, run_shortcut};
use crate::command_palette::PaletteFilter;

use super::open_list::OpenList;
use super::project_commands::ProjectCommandsState;
use super::state::Application;

const MOST_REMEMBERED_CHOICES: usize = 50;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChosenProjectCommand {
    pub source_file: PathBuf,
    pub name: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PaletteOnlyAction {
    NewTab(ShellId),
    SettingsPage(SettingsPage),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RecentChoice {
    Action(ShortcutAction),
    PaletteOnly(PaletteOnlyAction),
    ProjectCommand(ChosenProjectCommand),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OpenedPalette {
    pub pane: Option<PaneId>,
    pub filter: PaletteFilter,
}

#[derive(Default)]
pub struct CommandPaletteState {
    opened: Option<OpenedPalette>,
    recent_choices: Vec<RecentChoice>,
    last_visited_panes: Vec<PaneId>,
    pub(super) project_commands: ProjectCommandsState,
}

impl ChosenProjectCommand {
    pub fn of(command: &ProjectCommand) -> Self {
        Self {
            source_file: command.source_file.clone(),
            name: command.name.clone(),
        }
    }
}

impl CommandPaletteState {
    fn visit(&mut self, pane: PaneId) {
        self.last_visited_panes.retain(|visited| *visited != pane);
        self.last_visited_panes.insert(0, pane);
    }

    fn remember(&mut self, choice: RecentChoice) {
        self.recent_choices.retain(|earlier| *earlier != choice);
        self.recent_choices.insert(0, choice);
        self.recent_choices.truncate(MOST_REMEMBERED_CHOICES);
    }
}

impl Application {
    pub fn opened_palette(&self) -> Option<OpenedPalette> {
        let is_open = self.open_list == Some(OpenList::CommandPalette);
        self.command_palette.opened.filter(|_| is_open)
    }

    pub fn shows_palette_filter(&self, filter: PaletteFilter) -> bool {
        self.opened_palette()
            .is_some_and(|palette| palette.filter == filter)
    }

    pub fn pane_below_the_palette(&self) -> Option<PaneId> {
        self.opened_palette()?.pane
    }

    pub fn recent_choices(&self) -> &[RecentChoice] {
        &self.command_palette.recent_choices
    }

    pub fn panes_by_last_visit(&self) -> Vec<PaneId> {
        let open_panes = self.workspace.all_panes();
        let visited = &self.command_palette.last_visited_panes;
        let never_visited = open_panes.iter().filter(|pane| !visited.contains(pane));
        visited
            .iter()
            .filter(|pane| open_panes.contains(pane))
            .chain(never_visited)
            .copied()
            .collect()
    }

    pub(super) fn note_visited_pane(&mut self) {
        let open_panes = self.workspace.all_panes();
        self.command_palette
            .last_visited_panes
            .retain(|pane| open_panes.contains(pane));
        if let Some(pane) = self.workspace.focused_pane().map(|pane| pane.id) {
            self.command_palette.visit(pane);
        }
    }

    pub(super) fn remember_choice(&mut self, choice: RecentChoice) {
        self.command_palette.remember(choice);
    }

    pub(crate) fn switch_command_palette(&mut self, cx: &mut Context<Self>) {
        if self.opened_palette().is_some() {
            self.close_list(cx);
            return;
        }
        self.open_palette(PaletteFilter::All, cx);
    }

    pub(crate) fn switch_project_commands(&mut self, cx: &mut Context<Self>) {
        self.switch_palette_filter(PaletteFilter::Project, cx);
    }

    pub(crate) fn switch_agent_overview(&mut self, cx: &mut Context<Self>) {
        self.switch_palette_filter(PaletteFilter::Agents, cx);
    }

    fn switch_palette_filter(&mut self, filter: PaletteFilter, cx: &mut Context<Self>) {
        if self.shows_palette_filter(filter) {
            self.close_list(cx);
            return;
        }
        if self.opened_palette().is_some() {
            self.choose_palette_filter(filter, cx);
            return;
        }
        self.open_palette(filter, cx);
    }

    fn open_palette(&mut self, filter: PaletteFilter, cx: &mut Context<Self>) {
        let pane = self.workspace.focused_pane().map(|pane| pane.id);
        self.open_list = Some(OpenList::CommandPalette);
        self.command_palette.opened = Some(OpenedPalette { pane, filter });
        if let Some(pane) = pane {
            self.read_project_commands(pane);
        }
        self.give_keyboard_back(cx);
        cx.notify();
    }

    pub(crate) fn choose_palette_filter(&mut self, filter: PaletteFilter, cx: &mut Context<Self>) {
        if let Some(opened) = &mut self.command_palette.opened {
            opened.filter = filter;
            cx.notify();
        }
    }

    pub(crate) fn go_to_palette_pane(&mut self, pane: PaneId, cx: &mut Context<Self>) {
        self.close_list(cx);
        if self.workspace.pane(pane).is_some() {
            self.focus_pane(pane, cx);
        }
    }

    pub(crate) fn run_palette_action(&mut self, action: ShortcutAction, cx: &mut Context<Self>) {
        let Some(opened) = self.opened_palette() else {
            return;
        };
        if self.closes_without_its_pane(cx) {
            return;
        }
        if !self.availability_of(action, opened.pane).is_available() {
            return;
        }
        self.remember_choice(RecentChoice::Action(action));
        self.close_list(cx);
        let Some(pane) = opened.pane else {
            run_shortcut(self, action, cx);
            return;
        };
        run_in_pane(self, PaneShortcut { pane, action }, cx);
    }

    pub(crate) fn run_palette_only_action(
        &mut self,
        action: &PaletteOnlyAction,
        cx: &mut Context<Self>,
    ) {
        let Some(opened) = self.opened_palette() else {
            return;
        };
        if self.closes_without_its_pane(cx) {
            return;
        }
        self.remember_choice(RecentChoice::PaletteOnly(action.clone()));
        self.close_list(cx);
        if let Some(pane) = opened.pane {
            self.focus_pane(pane, cx);
        }
        match action {
            PaletteOnlyAction::NewTab(shell) => self.open_tab(shell, cx),
            PaletteOnlyAction::SettingsPage(page) => self.open_settings(*page, cx),
        }
    }

    pub(crate) fn closes_without_its_pane(&mut self, cx: &mut Context<Self>) -> bool {
        let is_gone = self
            .pane_below_the_palette()
            .is_some_and(|pane| self.workspace.pane(pane).is_none());
        if is_gone {
            self.close_list(cx);
        }
        is_gone
    }
}
