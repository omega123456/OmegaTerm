#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum WorktreeFilter {
    #[default]
    All,
    Ready,
    HasWork,
    Open,
    Other,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum WorktreeSection {
    Ready,
    HasWork,
    Open,
    Other,
    Checking,
}

impl WorktreeFilter {
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::Ready,
        Self::HasWork,
        Self::Open,
        Self::Other,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Ready => "Ready",
            Self::HasWork => "Has work",
            Self::Open => "Open",
            Self::Other => "Other",
        }
    }

    pub const fn includes(self, section: WorktreeSection) -> bool {
        matches!(
            (self, section),
            (Self::All, _)
                | (Self::Ready, WorktreeSection::Ready)
                | (Self::HasWork, WorktreeSection::HasWork)
                | (Self::Open, WorktreeSection::Open)
                | (Self::Other, WorktreeSection::Other)
        )
    }
}

impl WorktreeSection {
    pub const ALL: [Self; 5] = [
        Self::Ready,
        Self::HasWork,
        Self::Open,
        Self::Other,
        Self::Checking,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Ready => "Ready to remove",
            Self::HasWork => "Has work",
            Self::Open => "Open",
            Self::Other => "Other",
            Self::Checking => "Checking",
        }
    }

    pub const fn hint(self) -> Option<&'static str> {
        match self {
            Self::Ready => Some("Everything is in main"),
            Self::HasWork => Some("Not in main yet"),
            Self::Open => Some("In a pane"),
            Self::Other | Self::Checking => None,
        }
    }
}
