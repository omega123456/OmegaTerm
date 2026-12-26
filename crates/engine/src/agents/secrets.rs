const MARKS_OF_SECRETS: [&str; 5] = ["KEY", "TOKEN", "SECRET", "PASSWORD", "CREDENTIAL"];
const PARTS_OF_SECRET_NAMES: [&str; 10] = [
    "PASS",
    "PASSWD",
    "PASSPHRASE",
    "PWD",
    "AUTH",
    "DSN",
    "PAT",
    "JWT",
    "COOKIE",
    "BEARER",
];
const BEGINNINGS_OF_SECRETS: [&str; 7] =
    ["sk-", "ghp_", "github_pat_", "glpat-", "xox", "AKIA", "eyJ"];
const NAME_SEPARATORS: [char; 4] = ['_', '-', '.', ':'];
const VALUE_SEPARATORS: [char; 6] = ['=', ':', ',', ';', '"', '\''];
const PATH_BEGINNINGS: [char; 4] = ['/', '\\', '~', '.'];
const ADDRESS_AFTER_SCHEME: &str = "//";
const END_OF_LOGIN: char = '@';
const PASSWORD_SEPARATOR: char = ':';
const SHORTEST_RANDOM_TEXT: usize = 16;

pub fn is_secret_name(name: &str) -> bool {
    let capitals = name.to_uppercase();
    let has_secret_part = capitals
        .split(NAME_SEPARATORS)
        .any(|part| PARTS_OF_SECRET_NAMES.contains(&part));
    has_secret_part || MARKS_OF_SECRETS.iter().any(|mark| capitals.contains(mark))
}

pub fn holds_secret_value(word: &str) -> bool {
    has_password_in_address(word)
        || word
            .split(VALUE_SEPARATORS)
            .filter(|value| !is_path(value))
            .any(|value| has_known_beginning(value) || has_random_text(value))
}

fn has_password_in_address(word: &str) -> bool {
    word.split(ADDRESS_AFTER_SCHEME)
        .skip(1)
        .filter_map(|address| address.split_once(END_OF_LOGIN))
        .any(|(login, _)| login.contains(PASSWORD_SEPARATOR))
}

fn is_path(value: &str) -> bool {
    value.starts_with(PATH_BEGINNINGS) && !value.starts_with(ADDRESS_AFTER_SCHEME)
}

fn has_known_beginning(value: &str) -> bool {
    value
        .split(|character: char| !is_part_of_a_token(character))
        .any(|text| {
            BEGINNINGS_OF_SECRETS
                .iter()
                .any(|beginning| text.starts_with(beginning))
        })
}

const fn is_part_of_a_token(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '-')
}

fn has_random_text(value: &str) -> bool {
    value
        .split(|character: char| !character.is_ascii_alphanumeric())
        .any(is_random_text)
}

fn is_random_text(text: &str) -> bool {
    let is_long = text.len() >= SHORTEST_RANDOM_TEXT;
    let has_digits = text.contains(|character: char| character.is_ascii_digit());
    let has_letters = text.contains(|character: char| character.is_ascii_alphabetic());
    is_long && has_digits && has_letters
}
