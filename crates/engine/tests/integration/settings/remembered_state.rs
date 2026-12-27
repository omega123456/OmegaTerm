use std::collections::BTreeMap;
use std::fs;

use omegaterm_engine::contract::agent_hooks::{HookAnswer, RememberedHook};
use omegaterm_engine::contract::agents::AgentId;
use omegaterm_engine::contract::remembered_state::{
    RememberRequest, RememberedState, SettingsPage, WorktreeGrouping,
};
use omegaterm_engine::settings::remembered_state_file::RememberedStateFile;

use super::support::Home;

#[test]
fn everything_remembered_is_there_after_a_restart() {
    let home = Home::new();
    let mut file = RememberedStateFile::open(&home.folders);
    assert_eq!(*file.state(), RememberedState::default());

    file.remember(RememberRequest::HistoryImported).unwrap();
    file.remember(RememberRequest::TipsShown).unwrap();
    file.remember(RememberRequest::NotificationsDeclined)
        .unwrap();
    file.remember(RememberRequest::LastSettingsPage(SettingsPage::Keys))
        .unwrap();
    file.remember(RememberRequest::WorktreeGrouping(WorktreeGrouping::Project))
        .unwrap();
    let codex = AgentId("codex".into());
    let hook = RememberedHook {
        answer: Some(HookAnswer::Added),
        login_folders: ["/home/.codex".into()].into(),
    };
    file.remember_hook(&codex, hook.clone()).unwrap();

    assert_eq!(
        *RememberedStateFile::open(&home.folders).state(),
        RememberedState {
            history_imported: true,
            tips_shown: true,
            notifications_declined: true,
            last_settings_page: SettingsPage::Keys,
            worktree_grouping: WorktreeGrouping::Project,
            agent_hooks: BTreeMap::from([(codex, hook)]),
        }
    );
}

#[test]
fn a_damaged_state_file_only_brings_the_questions_back() {
    let home = Home::new();
    fs::write(home.folders.state_file(), "tips_shown = perhaps").unwrap();

    let mut file = RememberedStateFile::open(&home.folders);
    assert_eq!(*file.state(), RememberedState::default());

    file.remember(RememberRequest::TipsShown).unwrap();
    assert!(RememberedStateFile::open(&home.folders).state().tips_shown);
}

#[test]
fn remembering_something_twice_does_not_write_again() {
    let home = Home::new();
    let mut file = RememberedStateFile::open(&home.folders);
    file.remember(RememberRequest::TipsShown).unwrap();
    fs::remove_file(home.folders.state_file()).unwrap();

    file.remember(RememberRequest::TipsShown).unwrap();

    assert!(!home.folders.state_file().exists());
}
