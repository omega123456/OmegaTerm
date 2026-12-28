use omegaterm_engine::contract::shortcuts::ShortcutAction;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PaletteFilter {
    #[default]
    All,
    Project,
    Agents,
    Panes,
    Actions,
}

impl PaletteFilter {
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::Project,
        Self::Agents,
        Self::Panes,
        Self::Actions,
    ];

    pub const fn shown_by(action: ShortcutAction) -> Option<Self> {
        match action {
            ShortcutAction::ProjectCommands => Some(Self::Project),
            ShortcutAction::AgentOverview => Some(Self::Agents),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Project => "Project",
            Self::Agents => "Agents",
            Self::Panes => "Panes",
            Self::Actions => "Actions",
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::All => "palette-filter-all",
            Self::Project => "palette-filter-project",
            Self::Agents => "palette-filter-agents",
            Self::Panes => "palette-filter-panes",
            Self::Actions => "palette-filter-actions",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::All => Self::Project,
            Self::Project => Self::Agents,
            Self::Agents => Self::Panes,
            Self::Panes => Self::Actions,
            Self::Actions => Self::All,
        }
    }

    pub const fn previous(self) -> Self {
        match self {
            Self::All => Self::Actions,
            Self::Project => Self::All,
            Self::Agents => Self::Project,
            Self::Panes => Self::Agents,
            Self::Actions => Self::Panes,
        }
    }
}
