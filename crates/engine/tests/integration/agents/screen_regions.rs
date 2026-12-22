use omegaterm_engine::agents::rules::{RuleFile, ScreenReading};
use omegaterm_engine::contract::agents::ScreenFacts;

use super::stage::screen_text;

const CODEX_SCREEN: &str = "\
› first question
• old answer
  more of it
■ last block
  its detail
› typed text
  footer";

const PROMPT_BOX_SCREEN: &str = "\
output
last words

──── session ────
❯ typed text
─────────
  footer
";

fn is_region(region: &str, facts: &ScreenFacts, expected: &str) -> bool {
    let pattern = regex::escape(expected);
    let rules = format!(
        "id = \"test\"\n\
         [[rules]]\n\
         id = \"whole region\"\n\
         state = \"working\"\n\
         region = \"{region}\"\n\
         regex = ['''\n\\A{pattern}\\z''']\n"
    );
    let rules = RuleFile::parse(&rules).unwrap().into_rules();
    rules.read(facts) == ScreenReading::Working
}

#[track_caller]
fn assert_region(region: &str, screen: &str, expected: &str) {
    let facts = ScreenFacts {
        live_bottom: screen_text(screen),
        ..ScreenFacts::default()
    };
    assert!(is_region(region, &facts, expected), "{region} is different");
}

#[test]
fn the_whole_screen_loses_only_spaces_at_line_ends() {
    assert_region("whole_recent", "  one  \ntwo", "  one\ntwo");
}

#[test]
fn a_rule_without_a_region_reads_the_whole_screen() {
    let rules = "id = \"test\"\n[[rules]]\nid = \"any\"\nstate = \"idle\"\ncontains = [\"two\"]";
    let rules = RuleFile::parse(rules).unwrap().into_rules();
    let facts = ScreenFacts {
        live_bottom: screen_text("one\ntwo\nthree"),
        ..ScreenFacts::default()
    };

    assert_eq!(rules.read(&facts), ScreenReading::Idle);
}

#[test]
fn bottom_lines_count_empty_ones() {
    assert_region("bottom_lines(2)", "one\n\ntwo", "\ntwo");
    assert_region("bottom_lines(9)", "one\ntwo", "one\ntwo");
}

#[test]
fn bottom_non_empty_lines_do_not_count_empty_ones() {
    assert_region(
        "bottom_non_empty_lines(2)",
        "one\ntwo\n\nthree",
        "two\n\nthree",
    );
    assert_region("bottom_non_empty_lines(2)", "\n\n", "");
}

#[test]
fn top_non_empty_lines_do_not_count_empty_ones() {
    assert_region(
        "top_non_empty_lines(2)",
        "\none\n\ntwo\nthree",
        "\none\n\ntwo\n",
    );
    assert_region("top_non_empty_lines(2)", "", "");
}

#[test]
fn text_after_the_last_prompt_marker() {
    assert_region("after_last_prompt_marker", CODEX_SCREEN, "  footer");
    assert_region("after_last_prompt_marker", "no prompt", "no prompt");
    assert_region("after_last_prompt_marker", "›\nanswer", "answer");
}

#[test]
fn text_before_the_current_prompt_marker() {
    let before = CODEX_SCREEN.split("› typed").next().unwrap();
    assert_region("before_current_prompt_marker", CODEX_SCREEN, before);

    let answered_prompt = "› question\n• answer";
    assert_region(
        "before_current_prompt_marker",
        answered_prompt,
        answered_prompt,
    );
}

#[test]
fn the_whole_screen_only_without_a_current_prompt_marker() {
    let region = "whole_recent_without_current_prompt_marker";
    let answered_prompt = "› question\n✓ answer";

    assert_region(region, CODEX_SCREEN, "");
    assert_region(region, answered_prompt, answered_prompt);
}

#[test]
fn the_block_marker_above_the_current_prompt() {
    let region = "current_prompt_block_marker";

    assert_region(region, CODEX_SCREEN, "■ last block");
    assert_region(region, "› no block above", "");
    assert_region(region, "› question\n✗ answer", "");
}

#[test]
fn text_from_the_block_marker_above_the_current_prompt() {
    let region = "after_current_prompt_block_marker";
    let from_block = "■ last block\n  its detail\n› typed text\n  footer";

    assert_region(region, CODEX_SCREEN, from_block);
    assert_region(region, "› no block above", "");
}

#[test]
fn the_inside_of_the_prompt_box() {
    assert_region("prompt_box_body", PROMPT_BOX_SCREEN, "❯ typed text\n");
    assert_region("prompt_box_body", "one line\n─────\nno box", "");
}

#[test]
fn text_above_the_prompt_box() {
    let above = "output\nlast words\n\n";

    assert_region("above_prompt_box", PROMPT_BOX_SCREEN, above);
    assert_region("above_prompt_box", "no box", "no box");
}

#[test]
fn the_last_line_above_the_prompt_box() {
    let region = "last_non_empty_above_prompt_box";

    assert_region(region, PROMPT_BOX_SCREEN, "last words");
    assert_region(region, "─────\n❯\n─────", "");
}

#[test]
fn text_after_the_last_horizontal_rule() {
    let region = "after_last_horizontal_rule";

    assert_region(region, PROMPT_BOX_SCREEN, "  footer");
    assert_region(region, "no rule", "no rule");
    assert_region(region, "─── named rule\nafter", "after");
    assert_region(region, "─\nafter", "after");
    assert_region(
        region,
        "── two are too few\nafter",
        "── two are too few\nafter",
    );
}

#[test]
fn title_and_progress_are_regions_of_their_own() {
    let facts = ScreenFacts {
        live_bottom: screen_text("the screen"),
        title: "⠋ the title".into(),
        progress_code: "4;1;-1".into(),
        ..ScreenFacts::default()
    };

    assert!(is_region("osc_title", &facts, "⠋ the title"));
    assert!(is_region("osc_progress", &facts, "4;1;-1"));
}
