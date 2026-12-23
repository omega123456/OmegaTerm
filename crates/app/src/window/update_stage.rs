use omegaterm_engine::contract::agents::Percentage;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum UpdateStage {
    #[default]
    Nothing,
    Checking,
    UpToDate,
    NotReached,
    Available {
        version: String,
    },
    Downloading {
        version: String,
        percentage: Percentage,
    },
    Ready {
        version: String,
    },
    Postponed {
        version: String,
    },
    Failed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UpdateRequest {
    Check,
    Download,
    CancelDownload,
    Restart,
    InstallLater,
}
