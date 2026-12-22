use omegaterm_engine::agents::rules::{RuleFile, RuleFileError, RuleVersion};
use omegaterm_engine::contract::agents::AgentId;

fn problem_in(file: &str) -> RuleFileError {
    RuleFile::parse(file).unwrap_err()
}

fn problem_in_rule(rule: &str) -> RuleFileError {
    problem_in(&format!("id = 'test'\n[[rules]]\nid = 'broken'\n{rule}"))
}

fn version(text: &str) -> RuleVersion {
    RuleVersion::try_from(text.to_owned()).unwrap()
}

#[test]
fn a_file_for_a_newer_engine_is_refused_before_its_unknown_parts_are_read() {
    let file = "id = 'test'\nmin_engine_version = 4\nnew_field = 1\n";

    assert!(matches!(
        problem_in(file),
        RuleFileError::NeedsNewerEngine { needed: 4 }
    ));
}

#[test]
fn files_for_every_engine_up_to_three_are_accepted() {
    for engine in 1..=3 {
        let file = format!(
            "id = 'test'\nmin_engine_version = {engine}\n[[rules]]\nid = 'rule'\ncontains = ['yes']"
        );
        assert!(RuleFile::parse(&file).is_ok());
    }
}

#[test]
fn top_lines_need_version_three_of_the_engine() {
    let file = |engine: u32| {
        format!(
            "id = 'test'\nmin_engine_version = {engine}\n[[rules]]\nid = 'top'\nregion = 'top_non_empty_lines(3)'\ncontains = ['yes']"
        )
    };

    assert!(matches!(
        problem_in(&file(2)),
        RuleFileError::RegionNeedsNewerEngine { .. }
    ));
    assert!(RuleFile::parse(&file(3)).is_ok());
}

#[test]
fn broken_text_and_unknown_fields_are_refused() {
    assert!(matches!(
        problem_in("id = 'test"),
        RuleFileError::Unreadable(_)
    ));
    assert!(matches!(
        problem_in_rule("contains = ['yes']\nstrange = 1"),
        RuleFileError::Unreadable(_)
    ));
    assert!(matches!(
        problem_in_rule("any = [{ contain = ['yes'] }]"),
        RuleFileError::Unreadable(_)
    ));
}

#[test]
fn unknown_regions_are_refused() {
    for region in [
        "middle",
        "bottom_lines",
        "bottom_lines(two)",
        "middle_lines(2)",
    ] {
        let problem = problem_in_rule(&format!("region = '{region}'\ncontains = ['yes']"));
        assert!(problem.to_string().contains(region));
    }
}

#[test]
fn rules_that_check_nothing_are_refused() {
    assert!(matches!(problem_in("id = 'test'"), RuleFileError::NoRules));
    let empty_checks = [
        "",
        "not = [{ contains = ['yes'] }]",
        "any = [{}]",
        "contains = ['yes']\nnot = [{}]",
    ];
    for check in empty_checks {
        let problem = problem_in_rule(check);
        assert!(matches!(problem, RuleFileError::InvalidCheck { .. }));
    }
}

#[test]
fn invalid_patterns_are_refused_with_the_name_of_the_rule() {
    for check in ["regex = ['(']", "line_regex = ['[']"] {
        let problem = problem_in_rule(check);
        assert!(problem.to_string().contains("\"broken\""));
    }
}

#[test]
fn only_an_unknown_state_can_keep_the_status() {
    assert!(matches!(
        problem_in_rule("state = 'idle'\nskip_state_update = true\ncontains = ['yes']"),
        RuleFileError::SkipsWithState { .. }
    ));
}

#[test]
fn a_file_belongs_to_its_id_and_its_aliases() {
    let file = "id = 'one'\naliases = ['two']\n[[rules]]\nid = 'rule'\ncontains = ['yes']";
    let file = RuleFile::parse(file).unwrap();

    assert!(file.is_for(&AgentId("one".into())));
    assert!(file.is_for(&AgentId("two".into())));
    assert!(!file.is_for(&AgentId("three".into())));
}

#[test]
fn versions_are_compared_number_by_number() {
    assert!(version("2026.10.11.1") > version("2026.9.30.9"));
    assert!(version("2026.10.11.1") > version("2026.10.11"));
    assert_eq!(version("2026.10"), version("2026.10.0"));
    assert!(RuleVersion::try_from("2026.x".to_owned()).is_err());
    assert!(RuleVersion::try_from(String::new()).is_err());
}
