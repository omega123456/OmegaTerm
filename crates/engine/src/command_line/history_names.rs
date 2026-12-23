use std::fmt::Write;

const DISTRIBUTION_PREFIX: &str = "wsl_";
const CODE_START: char = '_';

pub fn of_distribution(name: &str) -> String {
    format!("{DISTRIBUTION_PREFIX}{}", with_codes(name))
}

fn with_codes(name: &str) -> String {
    name.bytes().fold(String::new(), |mut coded, byte| {
        let is_safe = byte.is_ascii_lowercase() || byte.is_ascii_digit();
        if is_safe {
            coded.push(char::from(byte));
            return coded;
        }
        let _ = write!(coded, "{CODE_START}{byte:02x}");
        coded
    })
}
