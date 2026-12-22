use omegaterm_engine::contract::agents::Percentage;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum UpdateStage {
    #[default]
    Nothing,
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
    Failed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UpdateRequest {
    Download,
    CancelDownload,
    Restart,
    InstallLater,
}
