use gpui::TestAppContext;
use omegaterm_app::command_palette::ranking::{MatchRank, SearchedTexts};
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::support::sample_application::SampleSetup;
use crate::support::sample_events::{branch_event, waiting_event};
use crate::support::sample_project::{package_command, package_source};
use crate::support::window_tester::WindowTester;

use super::support::{
    NEW_TABS_ON_A_MAC, ReadProject, SETTINGS_PAGES, deliver, folder_of, has_text, names,
    open_named_tab, open_palette, position_of, rename_shown_tab, run, search_and_choose,
    selected_row,
};

fn rank(name: &str, query: &str) -> Option<MatchRank> {
    let searched = SearchedTexts {
        name,
        related: vec!["~/code/omegaTerm · fix/resize".into(), "git branch".into()],
    };
    MatchRank::of(&searched, query)
}

#[test]
fn names_come_before_related_texts() {
    let name = "Split right in a new worktree";

    assert_eq!(rank(name, "split ri"), Some(MatchRank::NameStarts));
    assert_eq!(rank(name, "split wor"), Some(MatchRank::WordsStart));
    assert_eq!(rank(name, "tree"), Some(MatchRank::NameContains));
    assert_eq!(rank(name, "resize"), Some(MatchRank::Related));
    assert_eq!(rank(name, "tree branch"), Some(MatchRank::Related));
    assert_eq!(rank(name, "zebra"), None);
    assert_eq!(
        rank("screenshots:accept", "accept"),
        Some(MatchRank::WordsStart)
    );
    assert!(MatchRank::NameStarts < MatchRank::WordsStart);
    assert!(MatchRank::WordsStart < MatchRank::NameContains);
    assert!(MatchRank::NameContains < MatchRank::Related);
}

#[gpui::test]
fn ties_go_to_usable_rows_then_recent_ones_then_panes_actions_and_commands(
    cx: &mut TestAppContext,
) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    rename_shown_tab("Split notes", &mut window);
    let pane = open_named_tab("Work", &mut window);
    window.receive(waiting_event(pane));
    let folder = folder_of(pane, &window);
    let sources = vec![package_source(
        &folder,
        vec![package_command(&folder, "split-files", "split")],
    )];

    open_palette(&mut window);
    deliver(ReadProject::with(sources.clone()), &mut window);
    window.type_instead("split");
    assert_eq!(
        names(&mut window),
        [
            "Split notes",
            "Split right",
            "Split down",
            "split-files",
            "Split right in a new worktree",
            "Split down in a new worktree",
        ]
    );

    window.press("escape");
    search_and_choose("Split down", &mut window);
    open_palette(&mut window);
    deliver(ReadProject::with(sources), &mut window);
    window.type_instead("split");
    assert_eq!(names(&mut window)[..2], ["Split down", "Split notes"]);
}

#[gpui::test]
fn a_search_finds_branches_related_words_and_rows_that_are_not_listed(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    rename_shown_tab("Api", &mut window);
    let api = window.focused_pane();
    window.receive(branch_event(api, "fix/checkout"));
    open_named_tab("Work", &mut window);
    open_palette(&mut window);
    assert!(!names(&mut window).contains(&"Next tab".into()));

    window.type_instead("CHECKOUT");
    assert_eq!(names(&mut window), ["Api"]);
    window.type_instead("maximise");
    assert_eq!(names(&mut window), ["Zoom pane"]);
    window.type_instead("next  t");
    assert_eq!(names(&mut window)[0], "Next tab");
}

#[gpui::test]
fn copy_paste_and_the_palette_itself_are_never_offered(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    open_palette(&mut window);

    for left_out in [
        ShortcutAction::Copy,
        ShortcutAction::Paste,
        ShortcutAction::FindNext,
        ShortcutAction::FindPrevious,
        ShortcutAction::CommandPalette,
    ] {
        window.type_instead(left_out.label());
        assert!(!names(&mut window).contains(&left_out.label().into()));
    }
}

#[gpui::test]
fn a_search_without_matches_says_where_there_are_some(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    open_palette(&mut window);

    window.type_instead("Zebra");
    assert!(has_text("Nothing matches “Zebra”", &mut window));
    assert_eq!(selected_row(&mut window), None);
    window.press("enter");
    assert!(has_text("Nothing matches “Zebra”", &mut window));

    window.type_instead("rename");
    window.press("tab tab tab");
    assert!(has_text("Nothing matches “rename”", &mut window));
    assert!(has_text("All, 1", &mut window));
    window.press("tab");
    assert_eq!(position_of("Rename tab", &mut window), 0);
}

#[gpui::test]
fn a_new_search_starts_at_its_first_row(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    run(ShortcutAction::CommandPalette, &mut window);

    window.press("down down");
    window.type_instead("tab");

    let first = names(&mut window)[0].clone();
    assert!(selected_row(&mut window).unwrap().starts_with(&first));
}

#[gpui::test]
fn new_tabs_and_settings_pages_show_and_count_only_in_a_search(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    open_palette(&mut window);
    window.press("shift-tab");
    let listed = names(&mut window);

    for name in NEW_TABS_ON_A_MAC.into_iter().chain(SETTINGS_PAGES) {
        assert!(!listed.contains(&name.into()), "{name}");
    }
    assert!(has_text(&format!("Actions, {}", listed.len()), &mut window));

    window.type_instead("settings:");
    assert_eq!(names(&mut window), SETTINGS_PAGES);
    assert!(has_text("Actions, 6", &mut window));
    assert!(has_text("All, 6", &mut window));

    window.press("escape");
    assert_eq!(names(&mut window), listed);
}

#[gpui::test]
fn new_tabs_and_settings_pages_are_found_by_name_and_by_related_words(cx: &mut TestAppContext) {
    let mut window = WindowTester::open(SampleSetup::default(), cx);
    open_palette(&mut window);

    window.type_instead("new ba");
    assert_eq!(names(&mut window), ["New bash tab"]);
    window.type_instead("keys");
    assert_eq!(names(&mut window)[0], "Settings: Keys");
    window.type_instead("shortcuts");
    assert_eq!(names(&mut window), ["Settings: Keys"]);

    for related in ["terminal", "shell"] {
        window.type_instead(related);
        let found = names(&mut window);
        let has_all = NEW_TABS_ON_A_MAC
            .iter()
            .all(|name| found.contains(&(*name).into()));
        assert!(has_all, "{related}: {found:?}");
    }
    for related in ["preferences", "options"] {
        window.type_instead(related);
        let found = names(&mut window);
        assert_eq!(found[0], "Settings", "{related}");
        assert_eq!(found[1..], SETTINGS_PAGES, "{related}");
    }
}
