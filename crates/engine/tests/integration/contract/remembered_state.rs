use omegaterm_engine::contract::remembered_state::{RememberedState, SettingsPage};

#[test]
fn nothing_is_remembered_before_the_first_start() {
    let state = RememberedState::default();

    assert!(!state.history_imported);
    assert!(!state.tips_shown);
    assert!(!state.notifications_declined);
    assert_eq!(state.last_settings_page, SettingsPage::General);
}

#[test]
fn a_shortened_state_file_brings_back_only_what_is_missing() {
    let state: RememberedState =
        toml_edit::de::from_str("tips_shown = true\nlast_settings_page = \"keys\"").unwrap();

    assert!(state.tips_shown);
    assert!(!state.history_imported);
    assert_eq!(state.last_settings_page, SettingsPage::Keys);
}
