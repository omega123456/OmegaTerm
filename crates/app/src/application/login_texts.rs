use omegaterm_engine::contract::remote::LoginNotice;

use super::pane_state::PaneState;
use super::whereabouts::Whereabouts;

const LOGIN_FAILED: &str = "Login failed";
const CONNECTION_LOST: &str = "Connection lost";
const FOLDER_NOT_FOUND: &str = "Folder not found";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LoginProblem {
    pub label: &'static str,
    pub explanation: String,
}

impl PaneState {
    pub fn connecting_text(&self) -> Option<String> {
        match self.login_notice.as_ref()? {
            LoginNotice::Connecting(server) => Some(format!("Connecting to {server}")),
            _ => None,
        }
    }

    pub fn login_problem(&self) -> Option<LoginProblem> {
        let place = Whereabouts::of(self).name_in_a_sentence();
        match self.login_notice.as_ref()? {
            LoginNotice::Connecting(_) => None,
            LoginNotice::Failed(server) => Some(LoginProblem {
                label: LOGIN_FAILED,
                explanation: format!("Could not log in to {server}. This pane is on {place}."),
            }),
            LoginNotice::Lost(server) => Some(LoginProblem {
                label: CONNECTION_LOST,
                explanation: format!("The connection to {server} ended. This pane is on {place}."),
            }),
            LoginNotice::FolderNotFound { server, folder } => Some(LoginProblem {
                label: FOLDER_NOT_FOUND,
                explanation: format!(
                    "The folder {folder} could not be opened on {server}. This pane is in the home folder."
                ),
            }),
        }
    }

    pub(super) fn login_label(&self) -> Option<String> {
        self.connecting_text()
            .or_else(|| Some(self.login_problem()?.label.into()))
    }
}
