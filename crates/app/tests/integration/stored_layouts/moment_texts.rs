use jiff::civil::{Date, date, datetime};
use omegaterm_app::stored_layouts::moment_texts::{
    daily_snapshot_name, manual_snapshot_name, suggested_name, way_back_text,
};
use omegaterm_engine::contract::stored_layouts::Replacement;

const TODAY: Date = date(2027, 1, 2);

#[test]
fn manual_snapshots_tell_the_day_and_the_time() {
    let name = |day, hour| manual_snapshot_name(datetime(2027, 1, day, hour, 7, 0, 0), TODAY);

    assert_eq!(name(2, 9), "Today, 09:07");
    assert_eq!(name(1, 23), "Yesterday, 23:07");
}

#[test]
fn daily_snapshots_tell_the_start_of_the_day() {
    let name = |year, month, day| {
        daily_snapshot_name(datetime(year, month, day, 0, 0, 0, 0), date(2026, 12, 25))
    };

    assert_eq!(name(2026, 12, 25), "Start of today");
    assert_eq!(name(2026, 12, 24), "Start of yesterday");
    assert_eq!(name(2026, 12, 23), "Start of Wed 23 Dec");
    assert_eq!(name(2025, 12, 23), "Start of 23 Dec 2025");
}

#[test]
fn a_suggested_name_has_no_leading_zero_in_the_day() {
    assert_eq!(
        suggested_name(datetime(2026, 12, 3, 8, 5, 0, 0)),
        "Layout, 3 Dec 08:05"
    );
}

#[test]
fn the_way_back_tells_what_replaced_the_layout() {
    let texts = [
        Replacement::Loaded("Review".into()),
        Replacement::Reloaded("Review".into()),
        Replacement::Restored,
    ]
    .map(|replacement| way_back_text(&replacement));

    assert_eq!(
        texts,
        [
            "Before you loaded Review",
            "Before you reloaded Review",
            "Before the last restore",
        ]
    );
}
