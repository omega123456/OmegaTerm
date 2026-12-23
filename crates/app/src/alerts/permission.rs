#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum NotificationPermission {
    #[default]
    Unknown,
    NotAsked,
    Allowed,
    Denied,
    DecidedByWindows,
    NotInstalled,
}

impl NotificationPermission {
    pub const fn lets_notifications_through(self) -> bool {
        matches!(self, Self::Allowed | Self::DecidedByWindows)
    }

    pub const fn explanation(self) -> &'static str {
        match self {
            Self::Unknown => "omegaTerm is asking the system whether they are on.",
            Self::NotAsked => "Off. omegaTerm hasn't asked macOS yet.",
            Self::Allowed => "On. They show when omegaTerm is in the background.",
            Self::Denied => {
                "Off. macOS won't let omegaTerm ask again, so turn them on in System Settings."
            }
            Self::DecidedByWindows => {
                "Windows decides these. Change them in Settings, under System, then Notifications."
            }
            Self::NotInstalled => {
                "Off. macOS allows them only for an installed app, and this copy runs outside one."
            }
        }
    }
}
