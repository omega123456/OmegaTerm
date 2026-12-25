use std::path::PathBuf;

use gpui::{App, Entity};
use jiff::Timestamp;
use jiff::civil::{DateTime, datetime};
use omegaterm_app::application::state::Application;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::layout::{Layout, SplitTree, Tab};
use omegaterm_engine::contract::settings::Settings;
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::contract::stored_layouts::{
    Replacement, SavedLayout, Snapshot, Snapshots, StoredLayoutId, WayBack,
};

use crate::sample_window::{group, pane_with, sample_window, six_panes, tab, tab_in, two_panes};

const NARROW_SHARE: f64 = 0.35;
const WIDE_SHARE: f64 = 0.65;

pub fn review_id() -> StoredLayoutId {
    StoredLayoutId::from_file_name("review")
}

fn one_pane() -> SplitTree {
    pane_with(ShellId::Zsh)
}

fn tab_in_missing_folder(name: &str) -> Tab {
    let mut splits = one_pane();
    if let SplitTree::Pane(pane) = &mut splits {
        pane.folder = PathBuf::from("/code/old-shop");
    }
    tab(name, None, splits)
}

fn review() -> Layout {
    let shop = group("Shop website", 1);
    let project = group("omegaTerm", 0);
    let tabs = vec![
        tab_in(&shop, tab("Checkout tests", None, two_panes(WIDE_SHARE))),
        tab_in(&shop, tab_in_missing_folder("Old shop")),
        tab_in(&project, tab("Review", None, one_pane())),
        tab("Notes", None, one_pane()),
    ];
    Layout {
        active_tab: tabs.first().map(|tab| tab.id),
        groups: vec![shop, project],
        tabs,
        ..Layout::default()
    }
}

fn monitoring() -> Layout {
    let servers = group("Servers", 2);
    let tabs = vec![
        tab_in(&servers, tab("Six servers", None, six_panes())),
        tab_in(&servers, tab("Logs", None, two_panes(NARROW_SHARE))),
    ];
    Layout {
        active_tab: tabs.first().map(|tab| tab.id),
        groups: vec![servers],
        tabs,
        ..Layout::default()
    }
}

fn single_tab() -> Layout {
    Layout {
        tabs: vec![tab("Notes", None, one_pane())],
        ..Layout::default()
    }
}

fn saved(name: &str, layout: Layout) -> SavedLayout {
    SavedLayout {
        id: StoredLayoutId::from_file_name(name.to_lowercase()),
        name: name.into(),
        last_used: Timestamp::UNIX_EPOCH,
        layout,
    }
}

fn snapshot(taken: DateTime, layout: Layout) -> Snapshot {
    Snapshot {
        id: StoredLayoutId::from_file_name(taken.to_string()),
        taken,
        layout,
    }
}

fn snapshots() -> Snapshots {
    let at = |day, hour| datetime(2026, 12, day, hour, 5, 0, 0);
    Snapshots {
        manual: vec![
            snapshot(at(25, 11), review()),
            snapshot(at(23, 16), monitoring()),
        ],
        daily: vec![
            snapshot(at(25, 0), monitoring()),
            snapshot(at(24, 0), review()),
            snapshot(at(21, 0), single_tab()),
        ],
        way_back: Some(WayBack {
            replacement: Replacement::Loaded("Monitoring".into()),
            layout: review(),
        }),
    }
}

pub fn window_with_stored_layouts(settings: Settings, cx: &mut App) -> Entity<Application> {
    let application = sample_window(settings, cx);
    let long_name = "Everything for the release of the new shop website";
    let layouts = vec![
        saved("Review", review()),
        saved("Monitoring", monitoring()),
        saved(long_name, single_tab()),
    ];
    application.update(cx, |application, cx| {
        application.receive(Event::LayoutsChanged(layouts), cx);
        application.receive(Event::SnapshotsChanged(snapshots()), cx);
    });
    application
}
