const PRIVATE_COMMAND_START: char = ' ';
const ASSIGNMENT_MARK: char = '=';
const FOLDER_SEPARATORS: [char; 2] = ['/', '\\'];
const PLAIN_MARKS: &str = "-_.+:~/";

pub fn program_name(command: &str) -> Option<String> {
    if command.starts_with(PRIVATE_COMMAND_START) {
        return None;
    }
    let first_line = command.lines().find(|line| !line.trim().is_empty())?;
    let program = first_line
        .split_whitespace()
        .find(|word| !is_plain_assignment(word))?;
    if !is_plain_path(program) {
        return None;
    }
    let name = program.rsplit(FOLDER_SEPARATORS).next()?;
    let is_name = name.contains(char::is_alphanumeric);
    is_name.then(|| name.to_owned())
}

fn is_plain_assignment(word: &str) -> bool {
    word.split_once(ASSIGNMENT_MARK)
        .is_some_and(|(name, value)| is_plain(name) && is_plain(value))
}

fn is_plain_path(word: &str) -> bool {
    word.split(FOLDER_SEPARATORS).all(is_plain)
}

fn is_plain(text: &str) -> bool {
    text.chars()
        .all(|character| character.is_alphanumeric() || PLAIN_MARKS.contains(character))
}
