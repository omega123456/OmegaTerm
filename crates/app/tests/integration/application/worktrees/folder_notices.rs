use std::path::PathBuf;

use gpui::TestAppContext;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::layout::{Layout, LayoutPane, SplitTree};
use omegaterm_engine::contract::shortcuts::ShortcutAction;
use omegaterm_engine::contract::worktrees::{
    CreatedWorktree, RefusalReason, RefusedRepository, WorktreeEvent,
};

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::home;
use crate::support::window_tester::WindowTester;

use super::support::{open_dialog, wanted_worktree, window_in_a_repository, worktree_folder};

const HOOK_FAILED: &str = "The worktree is ready, but a git hook failed.";

fn missing_folder() -> PathBuf {
    home().join("a-worktree-that-is-gone")
}

fn gone_text() -> String {
    let folder = PathBuf::from("~").join("a-worktree-that-is-gone");
    format!(
        "The folder {} is gone. The pane opened in ~.",
        folder.display()
    )
}

fn layout_in(folder: PathBuf, cx: &mut TestAppContext) -> Layout {
    let window = WindowTester::open(SampleSetup::default(), cx);
    let mut layout = window.workspace().layout().clone();
    let first = &mut layout.tabs[0];
    if let SplitTree::Pane(pane) = &mut first.splits {
        *pane = LayoutPane {
            folder,
            ..pane.clone()
        };
    }
    layout
}

fn shows(window: &mut WindowTester<'_>, text: &str) -> bool {
    window.accessible("Status", text).is_some()
}

#[gpui::test]
fn a_failed_hook_is_told_beside_the_worktree_that_opened(cx: &mut TestAppContext) {
    let mut window = window_in_a_repository(cx);
    open_dialog(&mut window);
    window.press("enter");

    let created = WorktreeEvent::Created {
        wanted: wanted_worktree(&window).unwrap(),
        worktree: CreatedWorktree {
            folder: worktree_folder("quiet-otter"),
            has_hook_failed: true,
        },
    };
    window.receive(Event::Worktrees(created));

    assert_eq!(window.workspace().layout().tabs.len(), 2);
    assert!(shows(&mut window, HOOK_FAILED));
    window.click("OK");
    assert!(!window.is_on_screen("notice-strip"));
}

#[gpui::test]
fn a_restored_pane_whose_folder_is_gone_says_so(cx: &mut TestAppContext) {
    let layout = layout_in(missing_folder(), cx);
    let setup = SampleSetup {
        layout,
        ..SampleSetup::default()
    };

    let mut window = WindowTester::open(setup, cx);

    assert!(shows(&mut window, &gone_text()));
}

#[gpui::test]
fn reopening_a_pane_whose_folder_is_gone_says_so(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.press_shortcut(ShortcutAction::NewTerminal);
    let pane = window.focused_pane();
    window.receive(Event::Pane {
        pane,
        event: PaneEvent::FolderChanged(missing_folder()),
    });
    window.press_shortcut(ShortcutAction::ClosePane);
    assert!(!window.is_on_screen("notice-strip"));

    window.click("reopen");

    assert!(shows(&mut window, &gone_text()));
}

#[gpui::test]
fn several_folders_are_counted_and_each_only_once(cx: &mut TestAppContext) {
    let gone = layout_in(missing_folder(), cx);
    let other = layout_in(home().join("another-one-that-is-gone"), cx);
    let layout = Layout {
        tabs: [gone.tabs.clone(), other.tabs, gone.tabs].concat(),
        ..gone
    };
    let setup = SampleSetup {
        layout,
        ..SampleSetup::default()
    };

    let mut window = WindowTester::open(setup, cx);

    let text = "2 folders are gone. Their panes opened in ~.";
    assert!(shows(&mut window, text));
}

fn refuse_the_shop(window: &mut WindowTester<'_>, reason: RefusalReason) {
    let pane = window.focused_pane();
    let refused = RefusedRepository {
        folder: home().join("shop"),
        reason,
    };
    window.receive(Event::Pane {
        pane,
        event: PaneEvent::RepositoryRefused(Some(refused)),
    });
}

fn shop() -> String {
    PathBuf::from("~").join("shop").display().to_string()
}

#[gpui::test]
fn a_repository_on_another_computer_is_told_once(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);

    refuse_the_shop(&mut window, RefusalReason::LeadsToAnotherComputer);

    let text = format!(
        "The folder {} leads to a repository on another computer. Its branch and changes are \
         not shown.",
        shop()
    );
    assert!(shows(&mut window, &text));
    window.click("OK");
    assert!(!window.is_on_screen("notice-strip"));
    refuse_the_shop(&mut window, RefusalReason::LeadsToAnotherComputer);
    assert!(!window.is_on_screen("notice-strip"));
}

#[gpui::test]
fn a_repository_that_names_a_program_is_told(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);

    refuse_the_shop(&mut window, RefusalReason::NamesAProgram);

    let text = format!(
        "The settings of the repository {} name a program or another file. Its changes are not \
         shown.",
        shop()
    );
    assert!(shows(&mut window, &text));
}
