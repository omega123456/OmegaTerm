#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PaletteFilter {
    #[default]
    All,
    Project,
    Panes,
    Actions,
}

impl PaletteFilter {
    pub const ALL: [Self; 4] = [Self::All, Self::Project, Self::Panes, Self::Actions];

    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Project => "Project",
            Self::Panes => "Panes",
            Self::Actions => "Actions",
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::All => "palette-filter-all",
            Self::Project => "palette-filter-project",
            Self::Panes => "palette-filter-panes",
            Self::Actions => "palette-filter-actions",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::All => Self::Project,
            Self::Project => Self::Panes,
            Self::Panes => Self::Actions,
            Self::Actions => Self::All,
        }
    }

    pub const fn previous(self) -> Self {
        match self {
            Self::All => Self::Actions,
            Self::Project => Self::All,
            Self::Panes => Self::Project,
            Self::Actions => Self::Panes,
        }
    }
}
