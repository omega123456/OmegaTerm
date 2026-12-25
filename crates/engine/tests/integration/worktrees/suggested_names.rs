use omegaterm_engine::worktrees::names::suggested_name;

#[test]
fn a_suggested_name_is_two_words() {
    let name = suggested_name(&[]);
    let words: Vec<&str> = name.split('-').collect();
    assert_eq!(words.len(), 2);
    assert!(words.iter().all(|word| !word.is_empty()));
}

#[test]
fn a_suggested_name_is_never_taken() {
    let mut taken = Vec::new();
    for _ in 0..700 {
        let name = suggested_name(&taken);
        assert!(!taken.contains(&name));
        taken.push(name);
    }
}
