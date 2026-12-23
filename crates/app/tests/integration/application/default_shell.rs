use gpui::TestAppContext;
use omegaterm_app::application::shell_choice::ShellChoice;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::settings::{GeneralSettings, Settings};
use omegaterm_engine::contract::shells::ShellId;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

const NOTICE: &str = "settings.toml: bash isn't installed, so new tabs open zsh.";

#[gpui::test]
fn a_missing_default_shell_is_replaced_and_shown_as_a_problem(cx: &mut TestAppContext) {
    let setup = SampleSetup {
        settings: Settings {
            general: GeneralSettings {
                shell_mac: ShellId::Bash,
                ..GeneralSettings::default()
            },
            ..Settings::default()
        },
        ..SampleSetup::default()
    };
    let mut window = WindowTester::open(setup, cx);
    assert_eq!(*window.workspace().default_shell(), ShellId::Bash);

    window.receive(Event::ShellsFound(Vec::new()));

    assert_eq!(*window.workspace().default_shell(), ShellId::Zsh);
    assert!(window.accessible("Status", NOTICE).is_some());
}

#[test]
fn the_systems_own_shell_is_never_reported_as_missing() {
    let choice = ShellChoice::new(ShellId::PowerShell, Vec::new());

    assert_eq!(choice.usable(), ShellId::PowerShell);
    assert_eq!(choice.problem(), None);
}
