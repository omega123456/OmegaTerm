use std::path::PathBuf;
use std::sync::Arc;

use gpui::{App, Entity};
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::settings::{Settings, ThemeName};
use omegaterm_engine::contract::worktrees::{
    RepositoryPlace, StartingPoint, WorktreeEntry, WorktreeEvent, WorktreeOverview,
};

use crate::sample_events::home;
use crate::sample_window::from_pane;

pub fn light_settings() -> Settings {
    Settings::default().with_chosen_theme(ThemeName::Paper)
}

pub fn worktree_folder(name: &str) -> PathBuf {
    home().join("worktrees").join("omegaTerm").join(name)
}

pub fn main_checkout() -> RepositoryPlace {
    let folder = home().join("code").join("omegaTerm");
    RepositoryPlace {
        project: "omegaTerm".into(),
        main_folder: folder.clone(),
        folder,
        worktree: None,
    }
}

pub fn worktree_place(name: &str) -> RepositoryPlace {
    RepositoryPlace {
        folder: worktree_folder(name),
        worktree: Some(name.into()),
        ..main_checkout()
    }
}

pub fn repository_event(pane: PaneId, place: RepositoryPlace) -> Event {
    from_pane(pane, PaneEvent::RepositoryChanged(Some(place)))
}

pub fn worktree(name: &str) -> WorktreeEntry {
    WorktreeEntry {
        folder: worktree_folder(name),
        branch: Some(name.into()),
        is_main: false,
        lock: None,
        is_folder_missing: false,
    }
}

pub fn overview() -> WorktreeOverview {
    WorktreeOverview {
        place: main_checkout(),
        start: StartingPoint {
            name: "main".into(),
            commit: "0123456".into(),
            changed_files: Some(3),
        },
        worktrees: vec![
            WorktreeEntry {
                folder: main_checkout().folder,
                is_main: true,
                ..worktree("main")
            },
            worktree("command-alerts"),
        ],
        local_branches: vec!["main".into(), "command-alerts".into()],
        remote_branches: vec!["windows-arm".into()],
        new_folders_in: worktree_folder("any").parent().unwrap().into(),
        taken_folder_names: Vec::new(),
        suggested_name: "quiet-otter".into(),
    }
}

pub fn receive(application: &Entity<Application>, event: Event, cx: &mut App) {
    application.update(cx, |application, cx| application.receive(event, cx));
}

pub fn receive_overview(application: &Entity<Application>, cx: &mut App) {
    let event = WorktreeEvent::OverviewRead(Arc::new(overview()));
    receive(application, Event::Worktrees(event), cx);
}
