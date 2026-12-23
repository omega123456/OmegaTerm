use std::time::{Duration, Instant};

const SUCCESS_CODE: i32 = 0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExitStatus(pub i32);

impl ExitStatus {
    pub const SUCCESS: Self = Self(SUCCESS_CODE);

    pub const fn is_success(self) -> bool {
        self.0 == SUCCESS_CODE
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RunningCommand {
    pub text: Option<String>,
    pub started: Instant,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FinishedCommand {
    pub text: Option<String>,
    pub exit_status: ExitStatus,
    pub is_exit_status_known: bool,
    pub duration: Duration,
}

impl FinishedCommand {
    pub fn known_exit_status(&self) -> Option<ExitStatus> {
        self.is_exit_status_known.then_some(self.exit_status)
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum PaneActivity {
    #[default]
    Starting,
    WaitingForCommand,
    Running(RunningCommand),
    Ended(ExitStatus),
}

impl PaneActivity {
    pub const fn is_running(&self) -> bool {
        matches!(self, Self::Running(_))
    }
}
