use gpui::{Pixels, TestAppContext, px};
use omegaterm_engine::contract::shells::Platform;

use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

const LONG_NAME: &str = "Ubuntu-24.04-for-the-shop-website (WSL)";
const ENDLESS_NAME: &str =
    "Ubuntu-24.04-with-everything-for-the-shop-and-its-website-and-more (WSL)";
const WIDTH_OF_A_LETTER: f32 = 7.8;

fn chooser_with<'test>(linux_system: &str, cx: &'test mut TestAppContext) -> WindowTester<'test> {
    let setup = SampleSetup {
        platform: Platform::Windows,
        linux_systems: vec![linux_system.trim_end_matches(" (WSL)").into()],
        ..SampleSetup::default()
    };
    let mut window = WindowTester::open(setup, cx);
    window.click("new-tab-menu");
    window
}

fn width_of(name: &str) -> Pixels {
    name.chars().map(|_| px(WIDTH_OF_A_LETTER)).sum()
}

#[gpui::test]
fn the_chooser_is_wide_enough_for_a_long_shell_name(cx: &mut TestAppContext) {
    let mut window = chooser_with(LONG_NAME, cx);

    let name = window.place_of(&format!("name: {LONG_NAME}"));

    assert!(name.size.width >= width_of(LONG_NAME), "{name:?}");
}

#[gpui::test]
fn an_endless_shell_name_is_cut_inside_the_window_and_spoken_whole(cx: &mut TestAppContext) {
    let mut window = chooser_with(ENDLESS_NAME, cx);
    let window_width = window.cx.update(|window, _| window.viewport_size().width);

    let name = window.place_of(&format!("name: {ENDLESS_NAME}"));

    assert!(name.size.width < width_of(ENDLESS_NAME), "{name:?}");
    assert!(name.right() < window_width);
    let spoken = window.accessible_elements();
    assert!(
        spoken
            .iter()
            .any(|element| element.label().starts_with(ENDLESS_NAME))
    );
}

#[gpui::test]
fn a_linux_system_has_no_note_and_git_bash_keeps_its_own(cx: &mut TestAppContext) {
    let mut window = chooser_with("Ubuntu (WSL)", cx);

    assert!(window.accessible("MenuItem", "Ubuntu (WSL)").is_some());
    let git_bash = "Git Bash, No command line";
    assert!(window.accessible("MenuItem", git_bash).is_some());
}
