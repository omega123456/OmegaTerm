use std::path::PathBuf;

use omegaterm_engine::contract::events::{AgentWorktree, Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::worktrees::RepositoryPlace;

use super::sample_events::home;

pub fn main_folder() -> PathBuf {
    home().join("code").join("omegaTerm")
}

pub fn worktree_folder(name: &str) -> PathBuf {
    home().join(".worktrees").join("omegaTerm").join(name)
}

pub fn main_checkout() -> RepositoryPlace {
    RepositoryPlace {
        project: "omegaTerm".into(),
        main_folder: main_folder(),
        folder: main_folder(),
        worktree: None,
    }
}

pub fn place_in_worktree(name: &str) -> RepositoryPlace {
    RepositoryPlace {
        folder: worktree_folder(name),
        worktree: Some(name.into()),
        ..main_checkout()
    }
}

pub fn repository_event(pane: PaneId, place: RepositoryPlace) -> Event {
    Event::Pane {
        pane,
        event: PaneEvent::RepositoryChanged(Some(place)),
    }
}

pub fn worktree_event(pane: PaneId, name: &str) -> Event {
    repository_event(pane, place_in_worktree(name))
}

pub fn agent_without_place_event(pane: PaneId) -> Event {
    Event::Pane {
        pane,
        event: PaneEvent::AgentWorktreeChanged(Some(AgentWorktree {
            name: "Claude Code".into(),
            repository: None,
        })),
    }
}

pub fn agent_place_event(pane: PaneId, repository: RepositoryPlace) -> Event {
    let name = repository
        .worktree
        .as_ref()
        .unwrap_or(&repository.project)
        .clone();
    Event::Pane {
        pane,
        event: PaneEvent::AgentWorktreeChanged(Some(AgentWorktree {
            name,
            repository: Some(repository),
        })),
    }
}
