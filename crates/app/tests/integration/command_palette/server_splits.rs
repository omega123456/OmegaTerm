use gpui::TestAppContext;
use omegaterm_engine::contract::remote::ServerSplit;

use crate::support::events_elsewhere::{split_event, window_on};
use crate::support::sample_application::SampleSetup;
use crate::support::window_tester::WindowTester;

use super::support::{PALETTE, names, open_palette, rename_shown_tab, rows};

const LONG_SERVER: &str = "build-machine-7.internal.example.com";
const USUAL_NAMES: [&str; 2] = ["Split right", "Split right in a new worktree"];
const NAMES_ON_A_SERVER: [&str; 3] = [
    "Split right on web1",
    "Split right on this computer",
    "Split right in a new worktree",
];

fn found_with(typed_text: &str, window: &mut WindowTester<'_>) -> Vec<String> {
    window.type_instead(typed_text);
    names(window)
}

#[gpui::test]
fn a_search_for_split_right_finds_the_split_on_a_server(cx: &mut TestAppContext) {
    let mut window = window_on("web1", cx);
    rename_shown_tab("Work", &mut window);
    open_palette(&mut window);

    assert!(rows(&mut window).contains(&"Split right on web1, Cmd+D".into()));
    assert_eq!(found_with("split right", &mut window), NAMES_ON_A_SERVER);
    assert_eq!(
        found_with("web1", &mut window),
        ["Split right on web1", "Split down on web1"]
    );
    assert_eq!(
        found_with("local", &mut window)[..2],
        [
            "Split right on this computer",
            "Split down on this computer"
        ]
    );
}

#[gpui::test]
fn splits_on_this_computer_show_only_while_the_usual_ones_log_in(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    rename_shown_tab("Work", &mut window);
    open_palette(&mut window);
    assert_eq!(found_with("split right", &mut window), USUAL_NAMES);
    window.press("escape escape");

    let mut window = window_on("web1", cx);
    let pane = window.focused_pane();
    rename_shown_tab("Work", &mut window);
    open_palette(&mut window);
    assert_eq!(found_with("split right", &mut window), NAMES_ON_A_SERVER);

    window.receive(split_event(pane, Some(ServerSplit::NotRepeatable)));
    assert_eq!(names(&mut window), USUAL_NAMES);
}

#[gpui::test]
fn a_long_server_name_keeps_the_row_inside_the_palette(cx: &mut TestAppContext) {
    let mut window = window_on(&LONG_SERVER.repeat(4), cx);
    rename_shown_tab("Work", &mut window);
    open_palette(&mut window);
    window.type_instead("split right");

    let palette = window.place_of(PALETTE);
    let row = window.place_of("palette-row-0");
    let next_row = window.place_of("palette-row-1");

    assert!(row.right() <= palette.right());
    assert_eq!(row.size, next_row.size);
}
