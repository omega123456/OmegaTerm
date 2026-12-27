use omegaterm_engine::contract::agent_hooks::{AgentHook, AgentHookRequest, HookState};
use omegaterm_engine::contract::agents::Percentage;
use omegaterm_engine::contract::problems::SettingsProblem;

use crate::application::state::Application;
use crate::icons::ControlIcon;

use super::update_stage::{UpdateRequest, UpdateStage};

const NOTIFICATION_QUESTION: &str = "Get a notice when an agent needs you, or when an agent or a \
     long command finishes, while omegaTerm is in the background.";
const NOT_CHECKED_YET: &str = "It hasn't looked for a new version yet.";
const CHECKING: &str = "Looking for a new version\u{2026}";
const UP_TO_DATE: &str = "You have the newest version.";
const NOT_REACHED: &str = "GitHub can't be reached to look for a new version.";
const UPDATE_FAILED: &str = "Update failed. Your current version still works.";

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StripAnswer {
    OpenSettingsFile,
    TurnOnNotifications,
    DeclineNotifications,
    DismissFolderNotice,
    ChangeHook(AgentHookRequest),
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
            .or_else(|| folder_notice(application))
            .or_else(|| notification_question(application))
            .or_else(|| hook_question(application))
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

fn folder_notice(application: &Application) -> Option<StripNotice> {
    let notice = application.strip().folder_notice.as_ref()?;
    Some(StripNotice {
        icon: ControlIcon::Branch,
        text: notice.text(application.home()),
        downloaded: None,
        buttons: vec![StripButton {
            label: "OK",
            answer: StripAnswer::DismissFolderNotice,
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

const CLAUDE: &str = "claude";
const CLAUDE_QUESTION: &str = "Show Claude Code's worktree in tabs and panes? This adds a hook to Claude Code's settings that reports its current folder. Claude Code can resume without it.";

fn hook_question(application: &Application) -> Option<StripNotice> {
    let resumes_agents = application.settings().general.resume_agents;
    let is_open = |hook: &&AgentHook| hook.has_run && hook.state == HookState::NotAnswered;
    let hook = application
        .agent_hooks()
        .iter()
        .filter(|hook| resumes_agents || hook.agent.0 == CLAUDE)
        .find(is_open)?;
    Some(StripNotice {
        icon: ControlIcon::Sliders,
        text: hook_question_text(hook),
        downloaded: None,
        buttons: vec![
            StripButton {
                label: "Add hook",
                answer: StripAnswer::ChangeHook(AgentHookRequest::Add(hook.agent.clone())),
            },
            StripButton {
                label: "Not now",
                answer: StripAnswer::ChangeHook(AgentHookRequest::Decline(hook.agent.clone())),
            },
        ],
    })
}

fn hook_question_text(hook: &AgentHook) -> String {
    if hook.agent.0 == CLAUDE {
        return CLAUDE_QUESTION.into();
    }
    let name = &hook.name;
    let mut question = format!(
        "Let omegaTerm resume {name} after a restart? This adds a small hook to {name}'s settings."
    );
    if hook.agent.0 == "pi" {
        question.push_str(
            " The hook also reports Pi's current folder so the tab can show its worktree.",
        );
    }
    if hook.asks_for_approval {
        return format!("{question} {name} may then ask you to approve it.");
    }
    question
}

pub fn update_text(stage: &UpdateStage) -> String {
    match stage {
        UpdateStage::Nothing => NOT_CHECKED_YET.into(),
        UpdateStage::Checking => CHECKING.into(),
        UpdateStage::UpToDate => UP_TO_DATE.into(),
        UpdateStage::NotReached => NOT_REACHED.into(),
        UpdateStage::Available { version } => format!("Version {version} is available."),
        UpdateStage::Downloading { version, .. } => format!("Downloading {version}"),
        UpdateStage::Ready { version } | UpdateStage::Postponed { version } => {
            format!("{version} installs when you restart.")
        }
        UpdateStage::Failed => UPDATE_FAILED.into(),
    }
}

const fn update_choices(stage: &UpdateStage) -> &'static [(&'static str, UpdateRequest)] {
    match stage {
        UpdateStage::Nothing
        | UpdateStage::Checking
        | UpdateStage::UpToDate
        | UpdateStage::NotReached
        | UpdateStage::Postponed { .. } => &[],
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
    let downloaded = match stage {
        UpdateStage::Downloading { percentage, .. } => Some(*percentage),
        _ => None,
    };
    let choices = update_choices(stage);
    if choices.is_empty() {
        return None;
    }
    let buttons = choices.iter().map(|(label, request)| StripButton {
        label,
        answer: StripAnswer::Update(*request),
    });
    Some(StripNotice {
        icon: ControlIcon::Download,
        text: update_text(stage),
        downloaded,
        buttons: buttons.collect(),
    })
}
