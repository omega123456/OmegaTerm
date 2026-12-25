use std::fs;

use jiff::civil::date;
use omegaterm_engine::contract::layout::{Layout, SplitTree};
use omegaterm_engine::contract::problems::Problem;
use omegaterm_engine::contract::stored_layouts::{
    Replacement, Snapshot, SnapshotsRequest, WayBack,
};
use omegaterm_engine::workspace::state::{NewPaneDefaults, Workspace};

use crate::workspace::support::new_panes;

use super::support::{
    Home, OpenStore, file_count, has_an_agent, id, layout_called, layout_with_an_agent,
};

const HOURS_IN_A_DAY: i64 = 24;
const DAYS: usize = 12;

fn tab_names(snapshots: &[Snapshot]) -> Vec<&str> {
    snapshots
        .iter()
        .map(|snapshot| snapshot.layout.tabs[0].name.as_str())
        .collect()
}

fn pass_on(open: &OpenStore, layout: &Layout) {
    (open.store.receiver_of_earlier_layouts())(layout);
}

fn blank_layout(home: &Home) -> Layout {
    let defaults = NewPaneDefaults {
        home: home.folders.home(),
        ..new_panes()
    };
    Workspace::restore(&Layout::default(), defaults)
        .workspace
        .layout()
        .clone()
}

#[test]
fn only_the_last_five_manual_snapshots_are_kept() {
    let home = Home::new();
    let open = home.open().started();
    for name in ["1", "2", "3", "4", "5", "6"] {
        open.snapshots_after(SnapshotsRequest::Take(layout_called(name)));
    }
    drop(open);

    let manual = home.open().snapshots().manual;

    assert_eq!(manual.len(), 5);
    assert!(!tab_names(&manual).contains(&"1"));
    assert_eq!(file_count(&home.folders.manual_snapshots()), 5);
}

#[test]
fn the_newest_manual_snapshot_comes_first() {
    let home = Home::new();
    let open = home.open().started();
    open.snapshots_after(SnapshotsRequest::Take(layout_called("older")));
    home.wait(1);

    let snapshots = open.snapshots_after(SnapshotsRequest::Take(layout_called("newer")));

    assert_eq!(tab_names(&snapshots.manual), ["newer", "older"]);
    assert_eq!(snapshots.manual[1].id.as_str(), "2026-12-01T09-30-00");
}

#[test]
fn only_the_last_ten_daily_snapshots_are_kept() {
    let home = Home::new();
    let open = home.open().started();
    for day in 1..=DAYS {
        pass_on(&open, &layout_called(&day.to_string()));
        open.snapshots();
        home.wait(HOURS_IN_A_DAY);
    }
    drop(open);

    let daily = home.open().snapshots().daily;

    assert_eq!(
        tab_names(&daily),
        ["12", "11", "10", "9", "8", "7", "6", "5", "4", "3"]
    );
    assert_eq!(daily[0].taken.date(), date(2026, 12, 12));
}

#[test]
fn a_day_has_only_its_first_snapshot() {
    let home = Home::new();
    let open = home.open().started();
    pass_on(&open, &layout_called("morning"));
    home.wait(1);
    pass_on(&open, &layout_called("later"));

    let snapshots = open.snapshots();

    assert_eq!(tab_names(&snapshots.daily), ["morning"]);
    assert!(open.has_no_event_after_closing());
}

#[test]
fn a_day_without_changes_makes_no_snapshot() {
    let home = Home::new();
    let open = home.open().started();
    let layout = layout_called("same");
    pass_on(&open, &layout);
    open.snapshots();
    home.wait(HOURS_IN_A_DAY);

    let reopened = Workspace::restore(&layout, new_panes()).workspace;
    pass_on(&open, reopened.with_tab_bar_width(333.0).layout());

    assert!(open.has_no_event_after_closing());
}

#[test]
fn a_blank_layout_never_takes_the_place_of_a_good_one() {
    let home = Home::new();
    let open = home.open().started();

    pass_on(&open, &Layout::default());
    pass_on(&open, &blank_layout(&home));

    assert!(open.has_no_event_after_closing());
}

#[test]
fn one_tab_in_another_folder_is_not_blank() {
    let home = Home::new();
    let open = home.open().started();
    let mut layout = blank_layout(&home);
    if let SplitTree::Pane(pane) = &mut layout.tabs[0].splits {
        pane.folder = "projects".into();
    }

    pass_on(&open, &layout);

    assert_eq!(open.snapshots().daily.len(), 1);
}

#[test]
fn manual_and_daily_snapshots_have_their_own_limits() {
    let home = Home::new();
    let open = home.open().started();
    pass_on(&open, &layout_called("daily"));
    open.snapshots();
    for name in ["1", "2", "3", "4", "5", "6"] {
        open.snapshots_after(SnapshotsRequest::Take(layout_called(name)));
    }
    drop(open);

    let snapshots = home.open().snapshots();

    assert_eq!(snapshots.daily.len(), 1);
    assert_eq!(snapshots.manual.len(), 5);
}

#[test]
fn the_way_back_survives_a_restart_until_it_is_forgotten() {
    let home = Home::new();
    let way_back = WayBack {
        replacement: Replacement::Loaded("Morning review".into()),
        layout: Layout {
            loaded_from: Some(id("everyday")),
            ..layout_called("before")
        },
    };
    let first = home.open().started();
    first.snapshots_after(SnapshotsRequest::KeepWayBack(way_back.clone()));
    drop(first);

    let second = home.open();
    assert_eq!(second.snapshots().way_back, Some(way_back));
    second.snapshots_after(SnapshotsRequest::ForgetWayBack);
    drop(second);

    assert_eq!(home.open().snapshots().way_back, None);
}

#[test]
fn every_reason_for_a_way_back_can_be_written_and_read() {
    let home = Home::new();
    for replacement in [
        Replacement::Loaded("a".into()),
        Replacement::Reloaded("b".into()),
        Replacement::Restored,
    ] {
        let way_back = WayBack {
            replacement,
            layout: layout_called("before"),
        };
        let open = home.open().started();
        open.snapshots_after(SnapshotsRequest::KeepWayBack(way_back.clone()));
        drop(open);
        assert_eq!(home.open().snapshots().way_back, Some(way_back));
    }
}

#[test]
fn damaged_snapshots_are_kept_aside() {
    let home = Home::new();
    let daily = home.folders.daily_snapshots().join("2026-11-30.toml");
    fs::write(&daily, "taken = 1").unwrap();
    fs::write(home.folders.way_back_file(), b"\xff\xfe").unwrap();

    let open = home.open();

    let kept_as = daily.with_extension("damaged");
    assert_eq!(open.problem(), Problem::DamagedStoredLayoutKept { kept_as });
    assert!(matches!(
        open.problem(),
        Problem::DamagedStoredLayoutKept { .. }
    ));
    let snapshots = open.snapshots();
    assert!(snapshots.daily.is_empty());
    assert_eq!(snapshots.way_back, None);
}

#[test]
fn a_snapshot_that_cannot_be_written_is_reported() {
    let home = Home::new();
    let open = home.open().started();
    fs::remove_dir_all(home.folders.root()).unwrap();

    open.store
        .change_snapshots(SnapshotsRequest::Take(layout_called("lost")));

    assert!(matches!(open.problem(), Problem::SnapshotNotKept { .. }));
    assert!(open.snapshots().manual.is_empty());
}

#[test]
fn snapshots_and_the_way_back_hold_no_agents() {
    let home = Home::new();
    let open = home.open().started();
    pass_on(&open, &layout_with_an_agent());
    open.snapshots();
    open.snapshots_after(SnapshotsRequest::Take(layout_with_an_agent()));

    let snapshots = open.snapshots_after(SnapshotsRequest::KeepWayBack(WayBack {
        replacement: Replacement::Restored,
        layout: layout_with_an_agent(),
    }));

    assert!(!has_an_agent(&snapshots.daily[0].layout));
    assert!(!has_an_agent(&snapshots.manual[0].layout));
    assert!(!has_an_agent(&snapshots.way_back.unwrap().layout));
}
