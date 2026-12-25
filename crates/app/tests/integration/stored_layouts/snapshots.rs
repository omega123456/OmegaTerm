use gpui::TestAppContext;
use jiff::civil::{DateTime, datetime};
use omegaterm_engine::contract::events::Event;
use omegaterm_engine::contract::problems::Problem;
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::stored_layouts::{
    Replacement, Snapshots, SnapshotsRequest, WayBack,
};

use crate::support::window_tester::WindowTester;

use super::support::{
    id, last_saved, last_way_back, layout_with_tabs, open_row, snapshot, window_with_snapshots,
    with_folder,
};

const THIS_MORNING: DateTime = datetime(2026, 12, 25, 9, 5, 0, 0);
const YESTERDAY: DateTime = datetime(2026, 12, 24, 0, 3, 0, 0);

fn open_snapshots(cx: &mut TestAppContext) -> WindowTester<'_> {
    let gone = with_folder(layout_with_tabs(&["old"]), "/a/folder/that/is/gone");
    let snapshots = Snapshots {
        manual: vec![snapshot(THIS_MORNING, layout_with_tabs(&["manual"]))],
        daily: vec![snapshot(YESTERDAY, gone)],
        way_back: Some(WayBack {
            replacement: Replacement::Loaded("Review".into()),
            layout: layout_with_tabs(&["before", "it"]),
        }),
    };
    let mut window = window_with_snapshots(snapshots, cx);
    window.click("show_snapshots");
    window
}

#[gpui::test]
fn snapshots_are_named_after_their_time(cx: &mut TestAppContext) {
    let mut window = open_snapshots(cx);

    for label in [
        "Today, 09:05, 1 tab, 1 pane",
        "Start of yesterday, 1 tab, 1 pane",
    ] {
        assert!(window.accessible("Button", label).is_some(), "{label}");
    }
}

#[gpui::test]
fn a_restored_snapshot_belongs_to_no_layout(cx: &mut TestAppContext) {
    let mut window = open_snapshots(cx);
    open_row(&mut window, &YESTERDAY.to_string());

    window.click("restore-snapshot");

    assert_eq!(window.tab_names(), ["old"]);
    assert_eq!(window.workspace().layout().loaded_from, None);
    assert!(window.accessible("Status", "Snapshot restored").is_some());
    let way_back = last_way_back(&window).unwrap();
    assert_eq!(way_back.replacement, Replacement::Restored);
}

#[gpui::test]
fn going_back_from_the_list_forgets_the_way_back(cx: &mut TestAppContext) {
    let mut window = open_snapshots(cx);

    window.click("go-back");

    assert_eq!(window.tab_names(), ["before", "it"]);
    assert!(
        window.has_sent(|request| {
            *request == Request::Snapshots(SnapshotsRequest::ForgetWayBack)
        })
    );
}

#[gpui::test]
fn taking_a_snapshot_keeps_the_list_open(cx: &mut TestAppContext) {
    let mut window = open_snapshots(cx);
    let layout = window.workspace().layout().clone();

    window.click("take-snapshot");

    assert!(window.has_sent(|request| {
        *request == Request::Snapshots(SnapshotsRequest::Take(layout.clone()))
    }));
    assert!(window.is_on_screen("snapshots-list"));
    assert!(window.accessible("Status", "Snapshot taken").is_some());
}

#[gpui::test]
fn a_snapshot_can_become_a_layout(cx: &mut TestAppContext) {
    let mut window = open_snapshots(cx);
    open_row(&mut window, &THIS_MORNING.to_string());

    window.click("keep-snapshot");
    window.press("enter");

    let saved = last_saved(&window).unwrap();
    assert_eq!(saved.name, "Layout, 25 Dec 09:05");
    assert_eq!(saved.id, id("layout-25-dec-09-05"));
    assert_eq!(saved.layout.tabs[0].name, "manual");
    assert_eq!(window.workspace().layout().loaded_from, None);
}

#[gpui::test]
fn problems_with_stored_files_are_told(cx: &mut TestAppContext) {
    let mut window = open_snapshots(cx);
    let reason = "the disk is full";
    let told = [
        (
            Problem::DamagedStoredLayoutKept {
                kept_as: "layouts/review.damaged".into(),
            },
            "A stored layout can't be read. It is kept as review.damaged.",
        ),
        (
            Problem::SavedLayoutNotChanged {
                reason: reason.into(),
            },
            "The saved layout wasn't changed: the disk is full",
        ),
        (
            Problem::SnapshotNotKept {
                reason: reason.into(),
            },
            "The snapshot wasn't kept: the disk is full",
        ),
    ];

    for (problem, note) in told {
        window.receive(Event::ProblemFound(problem));
        assert!(window.accessible("Status", note).is_some(), "{note}");
    }
}
