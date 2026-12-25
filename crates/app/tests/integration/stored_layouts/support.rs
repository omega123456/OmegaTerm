use std::path::PathBuf;

use gpui::TestAppContext;
use jiff::Timestamp;
use jiff::civil::DateTime;
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::layout::{Layout, SplitTree};
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::shells::ShellId;
use omegaterm_engine::contract::stored_layouts::{
    LayoutsRequest, NamedLayout, SavedLayout, Snapshot, Snapshots, SnapshotsRequest,
    StoredLayoutId, WayBack,
};
use omegaterm_engine::workspace::state::{NewPaneDefaults, Workspace};

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::home;
use crate::support::window_tester::WindowTester;

pub fn id(name: &str) -> StoredLayoutId {
    StoredLayoutId::from_file_name(name)
}

pub fn layout_with_tabs(names: &[&str]) -> Layout {
    let new_panes = NewPaneDefaults {
        shell: ShellId::Zsh,
        home: home(),
    };
    let empty = Workspace::restore(&Layout::default(), new_panes).workspace;
    let first_tab = empty.active_tab().unwrap().id;
    let first = empty.with_renamed_tab(first_tab, names[0]);
    let workspace = names[1..].iter().fold(first, |workspace, name| {
        let opened = workspace.open_tab(&ShellId::Zsh, None).workspace;
        let tab = opened.active_tab().unwrap().id;
        opened.with_renamed_tab(tab, name)
    });
    workspace.layout().clone()
}

pub fn with_folder(layout: Layout, folder: &str) -> Layout {
    let mut changed = layout;
    if let SplitTree::Pane(pane) = &mut changed.tabs[0].splits {
        pane.folder = PathBuf::from(folder);
    }
    changed
}

pub fn saved(name: &str, layout: Layout) -> SavedLayout {
    SavedLayout {
        id: id(name),
        name: name.into(),
        last_used: Timestamp::UNIX_EPOCH,
        layout,
    }
}

pub fn snapshot(taken: DateTime, layout: Layout) -> Snapshot {
    Snapshot {
        id: id(&taken.to_string()),
        taken,
        layout,
    }
}

pub fn window_with_layouts(layouts: Vec<SavedLayout>, cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.receive(Event::LayoutsChanged(layouts));
    window
}

pub fn window_with_snapshots(snapshots: Snapshots, cx: &mut TestAppContext) -> WindowTester<'_> {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    window.receive(Event::SnapshotsChanged(snapshots));
    window
}

pub fn open_row(window: &mut WindowTester<'_>, name: &str) {
    window.click(&format!("stored-{name}"));
}

pub fn last_saved(window: &WindowTester<'_>) -> Option<NamedLayout> {
    let requests = window.requests.all();
    requests
        .into_iter()
        .rev()
        .find_map(|request| match request {
            Request::Layouts(LayoutsRequest::Save(saved)) => Some(saved),
            _ => None,
        })
}

pub fn last_way_back(window: &WindowTester<'_>) -> Option<WayBack> {
    let requests = window.requests.all();
    requests
        .into_iter()
        .rev()
        .find_map(|request| match request {
            Request::Snapshots(SnapshotsRequest::KeepWayBack(way_back)) => Some(way_back),
            _ => None,
        })
}

pub fn has_sent_layouts(window: &WindowTester<'_>, wanted: &LayoutsRequest) -> bool {
    window.has_sent(|request| matches!(request, Request::Layouts(sent) if sent == wanted))
}
