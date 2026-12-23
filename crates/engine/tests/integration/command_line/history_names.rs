use std::collections::BTreeSet;

use omegaterm_engine::command_line::history_names::of_distribution;

#[test]
fn a_history_name_has_only_characters_that_fish_allows() {
    let name = of_distribution("Ubuntu-22.04 é_x");
    assert_eq!(name, "wsl__55buntu_2d22_2e04_20_c3_a9_5fx");
    let is_allowed = |character: char| character.is_ascii_alphanumeric() || character == '_';
    assert!(name.chars().all(is_allowed));
}

#[test]
fn two_distributions_never_share_a_history_even_where_case_does_not_count() {
    let distributions = [
        "debian", "Debian", "DEBIAN", "a-b", "a_b", "a b", "a_2db", "a.b", "ab",
    ];
    let names: BTreeSet<String> = distributions
        .into_iter()
        .map(|distribution| of_distribution(distribution).to_lowercase())
        .collect();
    assert_eq!(names.len(), distributions.len());
}
