use gpui::TestAppContext;
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::worktrees::{
    ChangedFile, CheckedWorktree, WorktreeContents, WorktreeEntry, WorktreeEvent, WorktreeState,
};

use crate::application::worktrees::support::{answer_list, choose_in_new_tab_menu};
use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{agent_event, branch_event};
use crate::support::window_tester::WindowTester;
use crate::support::worktrees::{main_checkout, place_in_worktree, repository_event};

use super::support::selected_row;

const BUTTON: &str = "agent-overview";
const BRANCH: &str = "review";
const NO_COUNT: &str = "Editing the tab bar, Done, Claude Code, omegaTerm, review";

#[gpui::test]
fn only_a_current_check_of_this_worktree_contributes_a_count(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    let pane = window.focused_pane();
    let place = place_in_worktree(BRANCH);
    window.receive(repository_event(pane, place.clone()));
    window.receive(branch_event(pane, BRANCH));
    window.receive(agent_event(pane, AgentStatus::Done));

    window.click(BUTTON);
    assert_eq!(selected_row(&mut window).unwrap(), NO_COUNT);
    window.press("escape");

    let entry = WorktreeEntry {
        folder: place.folder,
        branch: Some(BRANCH.into()),
        is_main: false,
        lock: None,
        is_folder_missing: false,
    };
    choose_in_new_tab_menu(&mut window, "Clean up worktrees");
    answer_list(
        &mut window,
        WorktreeEvent::ListRead {
            place: main_checkout(),
            worktrees: vec![entry.clone()],
        },
    );
    let changed = WorktreeContents {
        changed_files: vec![ChangedFile {
            path: "notes.md".into(),
            is_new: true,
        }],
        ..WorktreeContents::default()
    };
    window.receive(Event::Worktrees(WorktreeEvent::Checked(CheckedWorktree {
        worktree: entry,
        state: WorktreeState::Checked(changed),
    })));
    window.press("escape");
    window.click(BUTTON);

    assert_eq!(
        selected_row(&mut window).unwrap(),
        "Editing the tab bar, Done, Claude Code, omegaTerm, review, 1 changed"
    );
    window.receive(branch_event(pane, "other"));
    window.receive(branch_event(pane, BRANCH));
    assert_eq!(selected_row(&mut window).unwrap(), NO_COUNT);
}
