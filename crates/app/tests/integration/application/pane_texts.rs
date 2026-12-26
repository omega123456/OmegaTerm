use std::path::{Path, PathBuf};

use omegaterm_app::application::pane_state::{PaneState, PaneText, PaneTitle};
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::shells::{PaneLaunch, ShellId};

use crate::support::sample_events::{
    agent_event, branch_event, project_event, running_event, server_event,
};
use crate::support::worktrees::worktree_event;

const PROJECT: &str = "shop";
const BRANCH: &str = "main";

struct Shown {
    row: PaneText,
    header: PaneText,
}

fn texts_of(shell: ShellId, project: Option<&str>, events: &[fn(PaneId) -> Event]) -> Shown {
    let id = PaneId::unique();
    let launch = PaneLaunch {
        pane: id,
        shell,
        folder: PathBuf::from(PROJECT),
        first_command: None,
        resumed_agent: None,
        is_agent_wanted_now: false,
    };
    let mut pane = PaneState::starting(&launch, Path::new("home"));
    pane.receive(&PaneEvent::ProjectChanged(project.map(String::from)));
    pane.receive(&PaneEvent::BranchChanged(Some(BRANCH.into())));
    for event in events {
        let Event::Pane { event, .. } = event(id) else {
            panic!("only events of a pane belong here");
        };
        pane.receive(&event);
    }
    Shown {
        row: pane.text_in_a_row(),
        header: pane.text_in_a_header(),
    }
}

fn project_with(quiet: Option<&str>) -> PaneText {
    PaneText {
        title: PaneTitle::Project(PROJECT.into()),
        quiet: quiet.map(String::from),
        branch: None,
    }
}

fn name_with(name: &str, quiet: Option<&str>) -> PaneText {
    PaneText {
        title: PaneTitle::Name(name.into()),
        quiet: quiet.map(String::from),
        branch: None,
    }
}

fn with_branch(text: PaneText) -> PaneText {
    PaneText {
        branch: Some(BRANCH.into()),
        ..text
    }
}

fn container() -> ShellId {
    ShellId::Wsl("shop-backend".into())
}

fn claude_works(pane: PaneId) -> Event {
    agent_event(pane, AgentStatus::Working)
}

fn make_runs(pane: PaneId) -> Event {
    running_event(pane, "make")
}

fn enters_a_server(pane: PaneId) -> Event {
    server_event(pane, Some("web1"))
}

#[test]
fn an_idle_shell_that_its_mark_spells_out_shows_only_its_project() {
    let shown = texts_of(ShellId::Zsh, Some(PROJECT), &[]);

    assert_eq!(shown.row, project_with(None));
    assert_eq!(shown.header, with_branch(project_with(None)));
}

#[test]
fn an_idle_shell_with_a_shortened_mark_keeps_its_name_in_the_header() {
    let shells = [
        (ShellId::PowerShell7, "PowerShell 7"),
        (ShellId::GitBash, "Git Bash"),
        (container(), "shop-backend (WSL)"),
    ];
    for (shell, name) in shells {
        let shown = texts_of(shell, Some(PROJECT), &[]);

        assert_eq!(shown.row, project_with(None));
        assert_eq!(shown.header, with_branch(name_with(name, Some(PROJECT))));
    }
}

#[test]
fn a_command_goes_before_its_project() {
    let shown = texts_of(ShellId::Zsh, Some(PROJECT), &[make_runs]);

    let command = name_with("make", Some(PROJECT));
    assert_eq!(shown.row, command);
    assert_eq!(shown.header, with_branch(command));
}

#[test]
fn an_agent_on_this_computer_shows_its_shell_in_the_row_only() {
    let shown = texts_of(ShellId::Zsh, Some(PROJECT), &[claude_works]);

    assert_eq!(shown.row, project_with(Some("zsh")));
    let header = name_with("Claude Code", Some(PROJECT));
    assert_eq!(shown.header, with_branch(header));
}

#[test]
fn an_agent_elsewhere_shows_its_place_in_the_row_and_the_header() {
    let in_linux = texts_of(container(), Some(PROJECT), &[claude_works]);
    assert_eq!(in_linux.row, project_with(Some("SB")));
    let header = name_with("Claude Code", Some("SB · shop"));
    assert_eq!(in_linux.header, with_branch(header));

    let events = [claude_works, enters_a_server];
    let on_server = texts_of(container(), Some(PROJECT), &events);
    assert_eq!(on_server.row, project_with(Some("web1")));
    let header = name_with("Claude Code", Some("web1 · shop"));
    assert_eq!(on_server.header, with_branch(header));
}

#[test]
fn a_server_goes_before_its_command_and_project() {
    let idle = texts_of(ShellId::Zsh, Some(PROJECT), &[enters_a_server]);
    assert_eq!(idle.row, name_with("web1", Some(PROJECT)));

    let events = [enters_a_server, make_runs];
    let busy = texts_of(ShellId::Zsh, Some(PROJECT), &events);
    let command = name_with("web1: make", Some(PROJECT));
    assert_eq!(busy.row, command);
    assert_eq!(busy.header, with_branch(command));
}

#[test]
fn without_a_project_the_name_of_the_shell_or_the_agent_stays() {
    let idle = texts_of(ShellId::Zsh, None, &[]);
    assert_eq!(idle.row, name_with("zsh", None));

    let agent = texts_of(ShellId::Zsh, None, &[claude_works]);
    assert_eq!(agent.row, name_with("Claude Code", Some("zsh")));
}

fn is_in_a_worktree(pane: PaneId) -> Event {
    worktree_event(pane, "quiet-otter")
}

fn is_on_the_branch_of_the_worktree(pane: PaneId) -> Event {
    branch_event(pane, "worktree-quiet-otter")
}

fn belongs_to_the_main_project(pane: PaneId) -> Event {
    project_event(pane, "omegaTerm")
}

const IN_A_WORKTREE: [fn(PaneId) -> Event; 3] = [
    is_in_a_worktree,
    is_on_the_branch_of_the_worktree,
    belongs_to_the_main_project,
];

fn worktree_with(quiet: Option<&str>) -> PaneText {
    PaneText {
        title: PaneTitle::Worktree("quiet-otter".into()),
        ..project_with(quiet)
    }
}

#[test]
fn a_worktree_goes_before_its_project() {
    let shown = texts_of(ShellId::Zsh, None, &IN_A_WORKTREE);

    assert_eq!(shown.row, worktree_with(None));
    assert_eq!(shown.header, worktree_with(Some("omegaTerm")));
}

#[test]
fn an_agent_in_a_worktree_shows_the_worktree_and_the_project() {
    let events = [IN_A_WORKTREE.as_slice(), &[claude_works]].concat();
    let shown = texts_of(ShellId::Zsh, None, &events);

    assert_eq!(shown.row, worktree_with(Some("zsh")));
    let header = name_with("Claude Code", Some("quiet-otter · omegaTerm"));
    assert_eq!(shown.header, header);
}

#[test]
fn a_command_goes_before_its_worktree() {
    let events = [IN_A_WORKTREE.as_slice(), &[make_runs]].concat();
    let shown = texts_of(ShellId::Zsh, None, &events);

    assert_eq!(shown.row, name_with("make", Some("quiet-otter")));
    let header = name_with("make", Some("quiet-otter · omegaTerm"));
    assert_eq!(shown.header, header);
}

#[test]
fn a_branch_that_the_worktree_does_not_tell_is_shown() {
    let shown = texts_of(ShellId::Zsh, None, &[is_in_a_worktree]);

    assert_eq!(shown.header, with_branch(worktree_with(Some("omegaTerm"))));
}
