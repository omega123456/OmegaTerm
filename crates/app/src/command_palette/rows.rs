use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::project_commands::ProjectCommand;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::application::command_palette::{ChosenProjectCommand, PaletteOnlyAction};

use super::action_rows::name_of_action;
use super::filter::PaletteFilter;
use super::palette_only_rows::PaletteOnlyRow;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum RowKind {
    Pane,
    Action,
    ProjectCommand,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum RowIdentity {
    Pane(PaneId),
    Action(ShortcutAction),
    PaletteOnly(PaletteOnlyAction),
    ProjectCommand(ChosenProjectCommand),
}

#[derive(Clone, Debug)]
pub(super) struct PaneRow {
    pub pane: PaneId,
    pub name: String,
}

#[derive(Clone, Debug)]
pub(super) enum RowContent {
    Pane(PaneRow),
    Action(ShortcutAction),
    PaletteOnly(PaletteOnlyRow),
    ProjectCommand(Box<ProjectCommand>),
}

#[derive(Clone, Debug)]
pub(super) struct PaletteRow {
    pub content: RowContent,
    pub is_repeated_as_recent: bool,
}

impl RowKind {
    pub const fn is_in(self, filter: PaletteFilter) -> bool {
        match filter {
            PaletteFilter::All => true,
            PaletteFilter::Project => matches!(self, Self::ProjectCommand),
            PaletteFilter::Panes => matches!(self, Self::Pane),
            PaletteFilter::Actions => matches!(self, Self::Action),
        }
    }
}

impl RowContent {
    pub fn command(command: &ProjectCommand) -> Self {
        Self::ProjectCommand(Box::new(command.clone()))
    }

    pub const fn kind(&self) -> RowKind {
        match self {
            Self::Pane(_) => RowKind::Pane,
            Self::Action(_) | Self::PaletteOnly(_) => RowKind::Action,
            Self::ProjectCommand(_) => RowKind::ProjectCommand,
        }
    }

    pub fn identity(&self) -> RowIdentity {
        match self {
            Self::Pane(row) => RowIdentity::Pane(row.pane),
            Self::Action(action) => RowIdentity::Action(*action),
            Self::PaletteOnly(row) => RowIdentity::PaletteOnly(row.action.clone()),
            Self::ProjectCommand(command) => {
                RowIdentity::ProjectCommand(ChosenProjectCommand::of(command))
            }
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Pane(row) => &row.name,
            Self::Action(action) => name_of_action(*action),
            Self::PaletteOnly(row) => &row.name,
            Self::ProjectCommand(command) => &command.name,
        }
    }
}

impl PaletteRow {
    pub const fn listed(content: RowContent) -> Self {
        Self {
            content,
            is_repeated_as_recent: false,
        }
    }

    pub const fn recent(content: RowContent) -> Self {
        Self {
            content,
            is_repeated_as_recent: true,
        }
    }

    pub fn is_same_as(&self, other: &Self) -> bool {
        self.is_repeated_as_recent == other.is_repeated_as_recent
            && self.content.identity() == other.content.identity()
    }
}
