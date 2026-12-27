use gpui::TestAppContext;
use omegaterm_engine::contract::remembered_state::SettingsPage;
use omegaterm_engine::contract::settings::SettingChange;
use omegaterm_engine::contract::worktrees::WorktreeFolder;

use crate::support::sample_application::SampleSetup;

use super::panel_tester::PanelTester;

const LABEL: &str = "Worktree folder";
const USUAL_FOLDER: &str = "~/.worktrees/$project";
const REFUSAL: &str = "Not saved. Type a folder such as ~/.worktrees/$project. The folder in use is still ~/.worktrees/$project.";

fn field(cx: &mut TestAppContext) -> PanelTester<'_> {
    let setup = SampleSetup::default();
    let mut window = PanelTester::open_with(setup, SettingsPage::General, cx);
    window.go_to_with_tab_key(LABEL);
    window
}

fn change_to(folder: &str) -> SettingChange {
    SettingChange::WorktreeFolder(WorktreeFolder::try_from(folder.to_owned()).unwrap())
}

#[gpui::test]
fn a_folder_inside_the_repository_is_used_on_enter(cx: &mut TestAppContext) {
    let mut window = field(cx);
    assert_eq!(window.text_in_field(LABEL), USUAL_FOLDER);

    window.type_instead(".claude/worktrees");
    window.press("enter");

    assert!(window.has_changed_setting(&change_to(".claude/worktrees")));
}

#[gpui::test]
fn a_folder_that_can_not_be_used_is_refused_with_the_reason(cx: &mut TestAppContext) {
    let mut window = field(cx);

    window.type_instead("../copies");
    window.press("enter");

    assert!(window.accessible("Status", REFUSAL).is_some());
    window.press("escape");
    assert_eq!(window.text_in_field(LABEL), USUAL_FOLDER);
}
