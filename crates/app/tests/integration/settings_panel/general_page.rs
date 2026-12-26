use std::sync::Arc;

use gpui::TestAppContext;
use omegaterm_app::application::events::ApplicationEvent;
use omegaterm_app::window::update_stage::{UpdateRequest, UpdateStage};
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::problems::SettingsProblem;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::settings::{
    NewAgents, SettingChange, Settings, UndoStep, UpdateChecks,
};
use omegaterm_engine::contract::shells::{Platform, ShellId};

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::home;

use super::panel_tester::PanelTester;

#[gpui::test]
fn every_general_setting_can_be_changed(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::General, cx);

    window.click("ssh-command-line");
    window.click("sudo-command-line");
    window.use_control("Resume agents after a restart", "space");
    window.use_control("Ask before stopping a running command", "space");
    window.use_control("Opens in new tabs and splits", "enter down enter");
    window.use_control("Check for updates", "enter down enter");
    let new_agents = "When an agent starts others in the background";
    window.use_control(new_agents, "enter down enter");

    window.assert_changed(&SettingChange::SshCommandLine(false));
    window.assert_changed(&SettingChange::SudoCommandLine(false));
    window.assert_changed(&SettingChange::ResumeAgents(false));
    window.assert_changed(&SettingChange::NewAgents(NewAgents::BottomOfTab));
    window.assert_changed(&SettingChange::AskBeforeStopping(false));
    window.assert_changed(&SettingChange::DefaultShell(ShellId::Bash));
    window.assert_changed(&SettingChange::UpdateChecks(UpdateChecks::Weekly));
}

struct CommandLineSetting {
    label: &'static str,
    name: &'static str,
    change: fn(bool) -> SettingChange,
    settings_without_it: Settings,
}

fn expect_to_switch_and_bring_back_with_the_keyboard(
    setting: CommandLineSetting,
    cx: &mut TestAppContext,
) {
    let CommandLineSetting {
        label,
        name,
        change,
        settings_without_it,
    } = setting;
    let mut window = PanelTester::open(SettingsPage::General, cx);
    window.use_control(label, "space");
    window.assert_changed(&change(false));

    window.use_settings(settings_without_it);
    let before = UndoStep::Settings(Arc::new(Settings::default()));
    window.receive(Event::NextUndoChanged(Some(before)));

    let undo = format!("Undo: {name} off");
    assert!(window.accessible("Button", &undo).is_some());
    window.use_control("Reset this page", "enter");
    let elements = window.accessible_elements();
    let question = elements.iter().find(|element| element.role() == "Alert");
    let named = format!("Reset this page? {name} to on.");
    assert!(question.unwrap().label().starts_with(&named));
    window.click("accept-page-reset");
    window.assert_changed_in_one_step(&[change(true)]);
}

#[gpui::test]
fn the_command_line_over_ssh_is_switched_and_brought_back_with_the_keyboard(
    cx: &mut TestAppContext,
) {
    let mut without_ssh = Settings::default();
    without_ssh.general.ssh_command_line = false;
    let setting = CommandLineSetting {
        label: "Use the command line over SSH",
        name: "the command line over SSH",
        change: SettingChange::SshCommandLine,
        settings_without_it: without_ssh,
    };
    expect_to_switch_and_bring_back_with_the_keyboard(setting, cx);
}

#[gpui::test]
fn the_command_line_after_sudo_is_switched_and_brought_back_with_the_keyboard(
    cx: &mut TestAppContext,
) {
    let mut without_sudo = Settings::default();
    without_sudo.general.sudo_command_line = false;
    let setting = CommandLineSetting {
        label: "Use the command line after sudo and su",
        name: "the command line after sudo and su",
        change: SettingChange::SudoCommandLine,
        settings_without_it: without_sudo,
    };
    expect_to_switch_and_bring_back_with_the_keyboard(setting, cx);
}

#[gpui::test]
fn on_windows_the_page_offers_the_windows_shells(cx: &mut TestAppContext) {
    let setup = SampleSetup {
        platform: Platform::Windows,
        ..SampleSetup::default()
    };
    let mut window = PanelTester::open_with(setup, SettingsPage::General, cx);

    window.use_control("Opens in new tabs and splits", "enter down enter");

    window.assert_changed(&SettingChange::DefaultShell(ShellId::Cmd));
}

#[gpui::test]
fn both_files_open_in_the_editor(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::General, cx);

    window.click("open-input-file");
    window.use_control("Open settings.toml", "enter");

    let folder = home().join(".omegaterm");
    let files = [folder.join("input.fish"), folder.join("settings.toml")];
    assert_eq!(window.system.edited_files(), files);
}

#[gpui::test]
fn every_mistake_in_the_file_is_listed_with_its_line(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::General, cx);
    let problem = |line, message: &str| SettingsProblem {
        line,
        message: message.into(),
    };

    window.receive(Event::SettingsProblemsChanged(vec![
        problem(Some(3), "There is no setting called \"fontsize\"."),
        problem(None, "The file can't be read."),
    ]));

    let first = "Line 3. There is no setting called \"fontsize\".";
    assert!(window.accessible("ListItem", first).is_some());
    let second = "The file can't be read.";
    assert!(window.accessible("ListItem", second).is_some());
}

#[gpui::test]
fn the_page_shows_the_state_of_an_update(cx: &mut TestAppContext) {
    let mut window = PanelTester::open(SettingsPage::General, cx);
    let version = || "0.4.0".to_owned();
    let version_text = format!("omegaTerm {}.", env!("CARGO_PKG_VERSION"));

    window.use_control("Check now", "enter");
    let check = ApplicationEvent::UpdateWanted(UpdateRequest::Check);
    assert!(window.events().contains(&check));

    for (stage, text) in [
        (
            UpdateStage::Nothing,
            "It hasn't looked for a new version yet.",
        ),
        (UpdateStage::Checking, "Looking for a new version\u{2026}"),
        (UpdateStage::UpToDate, "You have the newest version."),
        (
            UpdateStage::NotReached,
            "GitHub can't be reached to look for a new version.",
        ),
        (
            UpdateStage::Available { version: version() },
            "Version 0.4.0 is available.",
        ),
        (
            UpdateStage::Postponed { version: version() },
            "0.4.0 installs when you restart.",
        ),
        (
            UpdateStage::Failed,
            "Update failed. Your current version still works.",
        ),
    ] {
        window.change(|application, cx| application.show_update(stage, cx));
        let status = format!("{version_text} {text}");
        assert!(window.accessible("Status", &status).is_some(), "{text}");
    }
}
