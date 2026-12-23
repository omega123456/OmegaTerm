use omegaterm_engine::agents::rules::{RuleFile, ScreenReading};
use omegaterm_engine::contract::agents::ScreenFacts;

use super::stage::screen_text;

const SCREEN: &str = "\
Allow this command?
  1. Yes
  2. No
Press ENTER to choose";

fn read(rules: &str) -> ScreenReading {
    let facts = ScreenFacts {
        live_bottom: screen_text(SCREEN),
        ..ScreenFacts::default()
    };
    let file = format!("id = \"test\"\n{rules}");
    RuleFile::parse(&file).unwrap().into_rules().read(&facts)
}

fn matches(check: &str) -> bool {
    let rule = format!("[[rules]]\nid = \"rule\"\nstate = \"blocked\"\n{check}");
    read(&rule) == ScreenReading::NeedsYou
}

#[test]
fn contains_ignores_capitals_and_needs_every_text() {
    assert!(matches("contains = ['press enter', 'ALLOW']"));
    assert!(!matches("contains = ['press enter', 'deny']"));
}

#[test]
fn regex_sees_the_whole_region_and_needs_every_pattern() {
    assert!(matches(r"regex = ['(?s)command\?.*Yes', '\AAllow']"));
    assert!(!matches(r"regex = ['(?s)command\?.*Yes', '^  1']"));
}

#[test]
fn line_regex_sees_one_line_at_a_time() {
    assert!(matches(r"line_regex = ['^\s*1\. Yes$', '^\s*2\. No$']"));
    assert!(!matches(r"line_regex = ['Yes\s+2']"));
}

#[test]
fn word_boundaries_in_patterns_are_respected() {
    for matching in [
        r"regex = ['\bcommand\b']",
        r"line_regex = ['Yes\b']",
        r"regex = ['command\b{end}']",
        r"regex = ['choose\b$', '\bENTER\b']",
        r"regex = ['command\b{1}']",
    ] {
        assert!(matches(matching), "{matching}");
    }
    for missing in [
        r"regex = ['\bcomm\b']",
        r"line_regex = ['Ye\b']",
        r"regex = ['comm\b{end}']",
        r"regex = ['\\bcommand']",
    ] {
        assert!(!matches(missing), "{missing}");
    }
}

#[test]
fn all_needs_every_nested_check() {
    assert!(matches(
        "all = [{ contains = ['yes'] }, { contains = ['no'] }]"
    ));
    assert!(!matches(
        "all = [{ contains = ['yes'] }, { contains = ['maybe'] }]"
    ));
}

#[test]
fn any_needs_one_nested_check() {
    assert!(matches(
        "any = [{ contains = ['maybe'] }, { contains = ['no'] }]"
    ));
    assert!(!matches(
        "any = [{ contains = ['maybe'] }, { contains = ['never'] }]"
    ));
}

#[test]
fn not_refuses_any_nested_check() {
    assert!(matches(
        "contains = ['yes']\nnot = [{ contains = ['maybe'] }]"
    ));
    assert!(!matches(
        "contains = ['yes']\nnot = [{ contains = ['maybe'] }, { contains = ['no'] }]"
    ));
    assert!(matches(
        "contains = ['yes']\nnot = [{ not = [{ contains = ['no'] }] }]"
    ));
}

#[test]
fn checks_can_be_nested_deeply() {
    let check = r"
        contains = ['allow']
        any = [
          { contains = ['maybe'] },
          { all = [{ line_regex = ['Yes$'] }, { any = [{ regex = ['ENTER'] }] }], not = [{ contains = ['never'] }] },
        ]";
    assert!(matches(check));
}

#[test]
fn the_highest_priority_answers_and_the_first_rule_wins_a_tie() {
    let rule = |priority: i32, state: &str| {
        format!(
            "[[rules]]\nid = \"{state}\"\npriority = {priority}\nstate = \"{state}\"\ncontains = [\"yes\"]\n"
        )
    };

    let higher_wins = [rule(10, "idle"), rule(20, "working"), rule(5, "blocked")].concat();
    assert_eq!(read(&higher_wins), ScreenReading::Working);

    let first_wins = [rule(10, "idle"), rule(10, "working")].concat();
    assert_eq!(read(&first_wins), ScreenReading::Idle);

    let below_zero = [rule(-1, "idle"), rule(0, "blocked")].concat();
    assert_eq!(read(&below_zero), ScreenReading::NeedsYou);
}

#[test]
fn unknown_counts_as_no_match_even_above_a_rule_that_matches() {
    let rules = "
        [[rules]]
        id = 'typing'
        priority = 20
        state = 'unknown'
        contains = ['yes']

        [[rules]]
        id = 'idle'
        priority = 10
        state = 'idle'
        contains = ['yes']";
    assert_eq!(read(rules), ScreenReading::Unrecognised);

    let without_state = "[[rules]]\nid = 'rule'\ncontains = ['yes']";
    assert_eq!(read(without_state), ScreenReading::Unrecognised);
}

#[test]
fn a_rule_can_keep_the_status_as_it_is() {
    let rules = "
        [[rules]]
        id = 'viewer'
        state = 'unknown'
        skip_state_update = true
        contains = ['yes']";
    assert_eq!(read(rules), ScreenReading::KeepStatus);
}

#[test]
fn visible_fields_are_accepted_and_ignored() {
    let rules = "
        [[rules]]
        id = 'rule'
        state = 'working'
        visible_idle = true
        visible_blocker = true
        visible_working = false
        contains = ['yes']";
    assert_eq!(read(rules), ScreenReading::Working);
}

#[test]
fn nothing_matches_an_unknown_screen() {
    let rules = "[[rules]]\nid = 'rule'\nstate = 'working'\ncontains = ['never']";
    assert_eq!(read(rules), ScreenReading::Unrecognised);
}
