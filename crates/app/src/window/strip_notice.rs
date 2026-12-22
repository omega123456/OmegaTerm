use gpui::Context;
use omegaterm_engine::contract::agents::Percentage;
use omegaterm_engine::contract::problems::SettingsProblem;
use omegaterm_engine::contract::remembered_state::RememberRequest;
use omegaterm_engine::contract::requests::Request;

use crate::application::events::ApplicationEvent;
use crate::application::state::Application;
use crate::icons::ControlIcon;

use super::update_stage::{UpdateRequest, UpdateStage};

const NOTIFICATION_QUESTION: &str = "Get a notice when an agent needs you or finishes while omegaTerm is in the background.";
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

fn update_notice(stage: &UpdateStage) -> Option<StripNotice> {
    match stage {
        UpdateStage::Nothing => None,
        UpdateStage::Available { version } => Some(StripNotice::about_update(
            format!("Version {version} is available."),
            &[("Download", UpdateRequest::Download)],
        )),
        UpdateStage::Downloading {
            version,
            percentage,
        } => Some(StripNotice {
            downloaded: Some(*percentage),
            ..StripNotice::about_update(
                format!("Downloading {version}"),
                &[("Cancel", UpdateRequest::CancelDownload)],
            )
        }),
        UpdateStage::Ready { version } => Some(StripNotice::about_update(
            format!("{version} installs when you restart."),
            &[
                ("Restart", UpdateRequest::Restart),
                ("Later", UpdateRequest::InstallLater),
            ],
        )),
        UpdateStage::Failed => Some(StripNotice::about_update(
            UPDATE_FAILED.into(),
            &[("Try again", UpdateRequest::Download)],
        )),
    }
}

impl StripNotice {
    fn about_update(text: String, buttons: &[(&'static str, UpdateRequest)]) -> Self {
        let buttons = buttons.iter().map(|(label, request)| StripButton {
            label,
            answer: StripAnswer::Update(*request),
        });
        Self {
            icon: ControlIcon::Download,
            text,
            downloaded: None,
            buttons: buttons.collect(),
        }
    }
}

impl Application {
    pub fn ask_about_notifications(&mut self, asks: bool, cx: &mut Context<Self>) {
        self.strip.asks_about_notifications = asks;
        cx.notify();
    }

    pub fn show_update(&mut self, stage: UpdateStage, cx: &mut Context<Self>) {
        self.strip.update = stage;
        cx.notify();
    }

    pub fn answer_strip(&mut self, answer: StripAnswer, cx: &mut Context<Self>) {
        match answer {
            StripAnswer::OpenSettingsFile => cx.open_with_system(&self.settings_file),
            StripAnswer::TurnOnNotifications => {
                self.ask_about_notifications(false, cx);
                cx.emit(ApplicationEvent::NotificationsAccepted);
            }
            StripAnswer::DeclineNotifications => {
                self.ask_about_notifications(false, cx);
                self.request(Request::Remember(RememberRequest::NotificationsDeclined));
            }
            StripAnswer::Update(UpdateRequest::Restart) => self.restart_when_agreed(cx),
            StripAnswer::Update(request) => cx.emit(ApplicationEvent::UpdateWanted(request)),
        }
    }
}
