use gpui::{App, Entity, InputEvent as _, MouseMoveEvent, Window, point, px};
use image::{GenericImage as _, RgbaImage};
use omegaterm_app::terminal_pane::first_start_tips::FirstStartFacts;
use omegaterm_app::terminal_pane::pane::TerminalPane;
use omegaterm_engine::contract::settings::{CursorShape, LookSettings, ThemeName};
use omegaterm_engine::contract::snapshot::{
    CellRange, Completion, CompletionList, Cursor, GridPoint, PaneSnapshot, ScrollPosition,
    SearchResults, TextArea,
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

    assert_matches_accepted("pane_cursor_shapes", &below_each_other(&pictures));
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

    assert_matches_accepted("pane_find", &picture);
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

    assert_matches_accepted("pane_tab_list", &picture);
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

    assert_matches_accepted("pane_first_start_tips", &picture);
}

const SCROLLED_OUTPUT: [&str; 7] = [
    "test layout::split ... ok",
    "test layout::close ... ok",
    "test shell::fish  ... ok",
    "test shell::zsh   ... ok",
    "test shell::bash  ... ok",
    "test wheel::turn  ... ok",
    "test wheel::stop  ... ok",
];

fn show_scrollbar(_: &Entity<TerminalPane>, window: &mut Window, cx: &mut App) {
    window.defer(cx, |window, cx| {
        window.draw(cx).clear(cx);
        let over_text = MouseMoveEvent {
            position: point(px(20.0), px(20.0)),
            ..MouseMoveEvent::default()
        };
        window.dispatch_event(over_text.to_platform_input(), cx);
    });
}

#[test]
fn the_scroll_to_bottom_button() {
    let mut snapshot = output(&SCROLLED_OUTPUT);
    snapshot.scroll = ScrollPosition {
        total_lines: 120,
        lines_below: 30,
    };

    let dark = PanePicture::new(px(168.0), snapshot.clone())
        .after(show_scrollbar)
        .take();
    assert_matches_accepted("pane_scroll_to_bottom", &dark);

    let light_look = LookSettings {
        theme: ThemeName::Paper,
        ..LookSettings::default()
    };
    let light = PanePicture::new(px(168.0), snapshot)
        .with_look(light_look)
        .after(show_scrollbar)
        .take();
    assert_matches_accepted("pane_scroll_to_bottom_light", &light);
}
