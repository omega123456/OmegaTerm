use gpui::px;
use image::{GenericImage as _, RgbaImage};
use omegaterm_app::terminal_pane::first_start_tips::FirstStartFacts;
use omegaterm_engine::contract::settings::CursorShape;
use omegaterm_engine::contract::snapshot::{
    CellRange, Completion, CompletionList, Cursor, GridPoint, PaneSnapshot, SearchResults, TextArea,
};

use super::pane_picture::PanePicture;
use super::snapshots::{cursor_at, output, output_and_command_line};
use crate::support::assert_matches_accepted;

const OUTPUT: [&str; 4] = [
    "error: expected a semicolon",
    "warning: no error here",
    "one more error follows",
    "another error",
];

fn range(visible_row: usize, first_column: usize, last_column: usize) -> CellRange {
    let point = |column| GridPoint {
        area: TextArea::Output,
        visible_row,
        column,
    };
    CellRange {
        first: point(first_column),
        last: point(last_column),
    }
}

fn below_each_other(pictures: &[RgbaImage]) -> RgbaImage {
    let width = pictures[0].width();
    let height = pictures[0].height();
    let count = u32::try_from(pictures.len()).unwrap();
    let mut all = RgbaImage::new(width, height * count);
    for (position, picture) in (0..count).zip(pictures) {
        all.copy_from(picture, 0, position * height).unwrap();
    }
    all
}

fn with_cursor(shape: CursorShape) -> PaneSnapshot {
    let mut snapshot = output_and_command_line(&[], &format!("a cursor like {shape:?}"));
    snapshot.command_line.as_mut().unwrap().cursor = Some(Cursor {
        requested_shape: Some(shape),
        ..cursor_at(0, 2)
    });
    snapshot
}

#[test]
fn the_four_cursor_shapes() {
    let pictures = [
        CursorShape::Bar,
        CursorShape::Block,
        CursorShape::Underline,
        CursorShape::Hollow,
    ]
    .map(|shape| PanePicture::new(px(44.0), with_cursor(shape)).take());

    assert_matches_accepted("pane-cursor-shapes", &below_each_other(&pictures));
}

#[test]
fn a_selection_over_several_rows() {
    let mut snapshot = output(&OUTPUT);
    snapshot.selection = Some(CellRange {
        first: range(0, 7, 7).first,
        last: range(2, 7, 7).last,
    });

    let picture = PanePicture::new(px(102.0), snapshot).take();

    assert_matches_accepted("pane-selection", &picture);
}

#[test]
fn found_matches_and_the_find_bar() {
    let mut snapshot = output(&OUTPUT);
    snapshot.search = Some(SearchResults {
        visible_matches: vec![
            range(0, 0, 4),
            range(1, 12, 16),
            range(2, 9, 13),
            range(3, 8, 12),
        ],
        current_match: Some(range(1, 12, 16)),
        current_number: 2,
        total: 7,
    });

    let picture = PanePicture::new(px(134.0), snapshot)
        .after(|pane, window, cx| pane.update(cx, |pane, cx| pane.find(window, cx)))
        .take();

    assert_matches_accepted("pane-find", &picture);
}

fn completion(text: &str, description: &str) -> Completion {
    Completion {
        text: text.into(),
        description: Some(description.into()),
    }
}

#[test]
fn the_tab_list() {
    let mut snapshot = output_and_command_line(&["some output"], "git checkout");
    snapshot.command_line.as_mut().unwrap().completions = Some(CompletionList {
        entries: vec![
            completion("checkout", "Switch branches or restore files"),
            completion("cherry", "Find commits yet to be applied upstream"),
            completion("cherry-pick", "Apply the changes of existing commits"),
        ],
        selected: Some(0),
        shared_prefix: "ch".into(),
    });

    let picture = PanePicture::new(px(168.0), snapshot).take();

    assert_matches_accepted("pane-tab-list", &picture);
}

#[test]
fn the_tips_of_the_first_start() {
    let snapshot = output_and_command_line(&["~"], "");
    let facts = FirstStartFacts {
        shell_name: "zsh".into(),
        has_copied_history: true,
        new_tab_keys: "Cmd+T".into(),
        split_right_keys: "Cmd+D".into(),
    };

    let picture = PanePicture::new(px(230.0), snapshot)
        .after(move |pane, _window, cx| pane.update(cx, |pane, cx| pane.show_tips(&facts, cx)))
        .take();

    assert_matches_accepted("pane-first-start-tips", &picture);
}
