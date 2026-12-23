use omegaterm_engine::contract::agents::Percentage;
use omegaterm_engine::contract::problems::SettingsProblem;

use crate::application::state::Application;
use crate::icons::ControlIcon;

use super::update_stage::{UpdateRequest, UpdateStage};

const NOTIFICATION_QUESTION: &str =
    "Get a notice when an agent needs you or finishes while omegaTerm is in the background.";
const UPDATE_FAILED: &str = "Update failed. Your current version still works.";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StripAnswer {
    OpenSettingsFile,
    TurnOnNotifications,
    DeclineNotifications,
    Update(UpdateRequest),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StripButton {
    pub label: &'static str,
    pub answer: StripAnswer,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StripNotice {
    pub icon: ControlIcon,
    pub text: String,
    pub downloaded: Option<Percentage>,
    pub buttons: Vec<StripButton>,
}

impl StripNotice {
    pub fn current(application: &Application) -> Option<Self> {
        settings_notice(&application.settings_problems())
            .or_else(|| notification_question(application))
            .or_else(|| update_notice(&application.strip().update))
    }
}

fn settings_notice(problems: &[SettingsProblem]) -> Option<StripNotice> {
    let (first, others) = problems.split_first()?;
    let place = first.line.map_or_else(
        || "settings.toml: ".to_owned(),
        |line| format!("settings.toml, line {line}: "),
    );
    let more = match others.len() {
        0 => String::new(),
        count => format!(" And {count} more."),
    };
    Some(StripNotice {
        icon: ControlIcon::Sliders,
        text: format!("{place}{}{more}", first.message),
        downloaded: None,
        buttons: vec![StripButton {
            label: "Open the file",
            answer: StripAnswer::OpenSettingsFile,
        }],
    })
}

fn notification_question(application: &Application) -> Option<StripNotice> {
    let is_open = application.strip().asks_about_notifications
        && !application.remembered().notifications_declined;
    is_open.then(|| StripNotice {
        icon: ControlIcon::Bell,
        text: NOTIFICATION_QUESTION.into(),
        downloaded: None,
        buttons: vec![
            StripButton {
                label: "Turn on",
                answer: StripAnswer::TurnOnNotifications,
            },
            StripButton {
                label: "Not now",
                answer: StripAnswer::DeclineNotifications,
            },
        ],
    })
}

pub fn update_text(stage: &UpdateStage) -> Option<String> {
    match stage {
        UpdateStage::Nothing => None,
        UpdateStage::Available { version } => Some(format!("Version {version} is available.")),
        UpdateStage::Downloading { version, .. } => Some(format!("Downloading {version}")),
        UpdateStage::Ready { version } | UpdateStage::Postponed { version } => {
            Some(format!("{version} installs when you restart."))
        }
        UpdateStage::Failed => Some(UPDATE_FAILED.into()),
    }
}

const fn update_choices(stage: &UpdateStage) -> &'static [(&'static str, UpdateRequest)] {
    match stage {
        UpdateStage::Nothing | UpdateStage::Postponed { .. } => &[],
        UpdateStage::Available { .. } => &[("Download", UpdateRequest::Download)],
        UpdateStage::Downloading { .. } => &[("Cancel", UpdateRequest::CancelDownload)],
        UpdateStage::Ready { .. } => &[
            ("Restart", UpdateRequest::Restart),
            ("Later", UpdateRequest::InstallLater),
        ],
        UpdateStage::Failed => &[("Try again", UpdateRequest::Download)],
    }
}

pub fn update_notice(stage: &UpdateStage) -> Option<StripNotice> {
    let is_postponed = matches!(stage, UpdateStage::Postponed { .. });
    let text = update_text(stage).filter(|_| !is_postponed)?;
    let downloaded = match stage {
        UpdateStage::Downloading { percentage, .. } => Some(*percentage),
        _ => None,
    };
    let buttons = update_choices(stage)
        .iter()
        .map(|(label, request)| StripButton {
            label,
            answer: StripAnswer::Update(*request),
        });
    Some(StripNotice {
        icon: ControlIcon::Download,
        text,
        downloaded,
        buttons: buttons.collect(),
    })
}
