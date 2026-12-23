use std::fmt::Write;

const SECRET_BYTES: usize = 16;
const DIGITS_FOR_A_BYTE: usize = 2;

pub fn new_secret() -> Result<String, getrandom::Error> {
    let mut bytes = [0; SECRET_BYTES];
    getrandom::fill(&mut bytes)?;
    Ok(bytes.iter().fold(String::new(), |mut secret, byte| {
        let _ = write!(secret, "{byte:02x}");
        secret
    }))
}

pub fn is_secret(text: &str) -> bool {
    let has_only_digits = text.chars().all(|digit| digit.is_ascii_hexdigit());
    has_only_digits && text.len() == SECRET_BYTES * DIGITS_FOR_A_BYTE
}
