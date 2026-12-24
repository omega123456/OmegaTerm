use omegaterm_engine::contract::shells::ShellId;

const MOST_LETTERS: usize = 3;
const MOST_LETTERS_BEFORE_A_NUMBER: usize = 2;
const MOST_DIGITS: usize = 2;

pub fn letters_of(shell: &ShellId) -> String {
    match shell {
        ShellId::PowerShell => "PS".into(),
        ShellId::PowerShell7 => "PS7".into(),
        ShellId::GitBash => "git".into(),
        ShellId::Wsl(container) => container_letters(container),
        ShellId::Zsh | ShellId::Bash | ShellId::Fish | ShellId::Cmd => shell.label(),
    }
}

pub fn container_letters(name: &str) -> String {
    let words = words_of(name);
    let Some(number) = first_number_of(name) else {
        return letters_without_a_number(name, &words);
    };
    let letters = first_letters(&words, MOST_LETTERS_BEFORE_A_NUMBER);
    let digits = beginning_of(number, MOST_DIGITS);
    format!("{letters}{digits}")
}

fn letters_without_a_number(name: &str, words: &[&str]) -> String {
    match words {
        [] => beginning_of(name, MOST_LETTERS),
        [only_word] => beginning_of(&only_word.to_uppercase(), MOST_LETTERS),
        several_words => first_letters(several_words, MOST_LETTERS),
    }
}

fn words_of(name: &str) -> Vec<&str> {
    name.split(|character: char| !character.is_alphabetic())
        .filter(|word| !word.is_empty())
        .collect()
}

fn first_number_of(name: &str) -> Option<&str> {
    name.split(|character: char| !character.is_ascii_digit())
        .find(|number| !number.is_empty())
}

fn first_letters(words: &[&str], most: usize) -> String {
    words
        .iter()
        .take(most)
        .filter_map(|word| word.to_uppercase().chars().next())
        .collect()
}

fn beginning_of(text: &str, length: usize) -> String {
    text.chars().take(length).collect()
}
