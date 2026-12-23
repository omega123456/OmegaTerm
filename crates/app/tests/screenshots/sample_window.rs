use std::path::PathBuf;
use std::sync::Arc;

use gpui::{App, Entity};
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::agents::AgentStatus;
use omegaterm_engine::contract::colours::ColourChanges;
use omegaterm_engine::contract::events::{Event, PaneEvent};
use omegaterm_engine::contract::identifiers::{GroupId, PaneId, TabId};
use omegaterm_engine::contract::layout::{
    GROUP_COLOURS, Group, Layout, LayoutPane, Split, SplitDirection, SplitTree, Tab, TabIcon,
};
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::contract::snapshot::{Cell, PaneSnapshot, SnapshotRow};

use crate::sample_application::{SampleSetup, agent_event, home, running_event};

pub fn sample_window(settings: Settings, cx: &mut App) -> Entity<Application> {
    let setup = SampleSetup {
        settings,
        layout: sample_layout(),
        ..SampleSetup::default()
    };
    let application = setup.open(cx).application;
    application.update(cx, |application, cx| {
        for event in sample_events(application) {
            application.receive(event, cx);
        }
    });
    application
}

fn sample_layout() -> Layout {
    let project = group("omegaTerm", 0);
    let shop = group("Shop website", 1);
    let servers = Group {
        is_folded: true,
        ..group("Servers", 2)
    };
    let tabs = vec![
        Tab {
            lists_panes: true,
            ..tab_in(
                &project,
                tab("Tab bar", Some(TabIcon::Wrench), three_panes()),
            )
        },
        tab_in(&project, tab("Resize bug", None, pane())),
        tab_in(&shop, tab("Checkout tests", None, pane())),
        tab_in(&shop, tab("Dev server", Some(TabIcon::Globe), pane())),
        tab_in(&servers, tab("staging-web", Some(TabIcon::Server), pane())),
        tab_in(&servers, tab("Nightly build", None, pane())),
        tab("Notes", Some(TabIcon::Book), pane()),
    ];
    Layout {
        active_tab: tabs.first().map(|tab| tab.id),
        groups: vec![project, shop, servers],
        tabs,
        ..Layout::default()
    }
}

fn group(name: &str, colour: usize) -> Group {
    Group {
        id: GroupId::unique(),
        name: name.into(),
        colour: GROUP_COLOURS[colour],
        is_folded: false,
        colors: ColourChanges::new(),
    }
}

fn tab(name: &str, icon: Option<TabIcon>, splits: SplitTree) -> Tab {
    Tab {
        id: TabId::unique(),
        name: name.into(),
        icon,
        group: None,
        lists_panes: false,
        focused_pane: *splits.pane_ids().last().unwrap(),
        zoomed_pane: None,
        colors: ColourChanges::new(),
        splits,
    }
}

fn tab_in(group: &Group, tab: Tab) -> Tab {
    Tab {
        group: Some(group.id),
        ..tab
    }
}

fn pane() -> SplitTree {
    SplitTree::Pane(LayoutPane {
        id: PaneId::unique(),
        shell: ShellId::Zsh,
        folder: home(),
    })
}

fn three_panes() -> SplitTree {
    let right = Split {
        first_share: 0.36,
        ..Split::in_half(SplitDirection::Stacked, pane(), pane())
    };
    let whole = Split {
        first_share: 0.54,
        ..Split::in_half(
            SplitDirection::SideBySide,
            pane(),
            SplitTree::Split(Box::new(right)),
        )
    };
    SplitTree::Split(Box::new(whole))
}

fn sample_events(application: &Application) -> Vec<Event> {
    let pane_of = |name: &str, position: usize| {
        let tabs = &application.workspace().layout().tabs;
        let tab = tabs.iter().find(|tab| tab.name == name).unwrap();
        tab.splits.pane_ids()[position]
    };
    let folders = application
        .workspace()
        .all_panes()
        .into_iter()
        .flat_map(|pane| {
            [
                from_pane(pane, PaneEvent::FolderChanged(project_folder())),
                from_pane(pane, PaneEvent::BranchChanged(Some("main".into()))),
                screen_event(pane),
            ]
        });
    folders
        .chain([
            agent_event(pane_of("Tab bar", 0), AgentStatus::Working),
            running_event(pane_of("Tab bar", 1), "cargo build --release"),
            agent_event(pane_of("Resize bug", 0), AgentStatus::NeedsYou),
            agent_event(pane_of("Checkout tests", 0), AgentStatus::Done),
            running_event(pane_of("Dev server", 0), "pnpm dev"),
            agent_event(pane_of("Nightly build", 0), AgentStatus::Failed),
        ])
        .collect()
}

fn project_folder() -> PathBuf {
    home().join("code/omegaTerm")
}

const fn from_pane(pane: PaneId, event: PaneEvent) -> Event {
    Event::Pane { pane, event }
}

fn screen_event(pane: PaneId) -> Event {
    let lines = [
        "~/code/omegaTerm main",
        "git status --short",
        "M src/tab_bar.rs",
    ];
    let output_rows = lines.into_iter().map(row).map(Arc::new).collect();
    let snapshot = PaneSnapshot {
        output_rows,
        ..PaneSnapshot::default()
    };
    from_pane(pane, PaneEvent::ScreenChanged(Arc::new(snapshot)))
}

fn row(text: &str) -> SnapshotRow {
    SnapshotRow {
        cells: text
            .chars()
            .map(|character| Cell {
                character,
                ..Cell::default()
            })
            .collect(),
        continues_on_next_row: false,
    }
}
