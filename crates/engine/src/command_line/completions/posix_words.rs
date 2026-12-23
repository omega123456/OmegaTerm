const HOME_MARK: char = '~';
const FOLDER_END: char = '/';
const BACKSLASH: char = '\\';
const SINGLE_QUOTE: char = '\'';
const DOUBLE_QUOTE: char = '"';
const HISTORY_MARK: char = '!';
const COMMAND_SEPARATORS: [char; 5] = [';', '|', '&', '(', '\n'];
const OTHER_WORD_ENDS: [char; 5] = [' ', '\t', ')', '<', '>'];
const WORDS_BEFORE_A_COMMAND: [&str; 11] = [
    "!", "{", "if", "then", "elif", "else", "while", "until", "do", "time", "sudo",
];
const ESCAPED_IN_DOUBLE_QUOTES: [char; 4] = [DOUBLE_QUOTE, BACKSLASH, '$', '`'];
const NEVER_SPECIAL: [char; 9] = ['_', '.', FOLDER_END, '-', '+', ',', ':', '@', '%'];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum Quoting {
    #[default]
    Backslashes,
    SingleQuotes,
    DoubleQuotes,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PosixWord {
    pub text: String,
    pub typed_length: usize,
    pub is_command: bool,
    pub starts_at_home: bool,
    quoting: Quoting,
}

impl PosixWord {
    pub fn before_cursor(before_cursor: &str) -> Self {
        let mut reader = WordReader::new();
        for character in before_cursor.chars() {
            reader.take(character);
        }
        reader.word
    }

    fn next_after(&self, separator: char) -> Self {
        let is_command = COMMAND_SEPARATORS.contains(&separator) || self.leads_to_command();
        Self {
            is_command,
            ..Self::default()
        }
    }

    fn leads_to_command(&self) -> bool {
        let is_missing = self.typed_length == 0;
        let is_before_a_command = WORDS_BEFORE_A_COMMAND.contains(&self.text.as_str());
        self.is_command && (is_missing || is_before_a_command)
    }

    pub fn folder(&self) -> &str {
        let end = self.text.rfind(FOLDER_END).map_or(0, |end| end + 1);
        &self.text[..end]
    }

    pub fn written(&self, text: &str) -> String {
        if let Some(inside_home) = text.strip_prefix(HOME_MARK).filter(|_| self.starts_at_home) {
            return format!("{HOME_MARK}{}", with_backslashes(inside_home));
        }
        match self.quoting {
            Quoting::Backslashes => with_backslashes(text),
            Quoting::SingleQuotes => in_quotes(SINGLE_QUOTE, &text.replace(SINGLE_QUOTE, r"'\''")),
            Quoting::DoubleQuotes => in_quotes(DOUBLE_QUOTE, &for_double_quotes(text)),
        }
    }
}

struct WordReader {
    word: PosixWord,
    open_quote: Option<char>,
    is_after_backslash: bool,
}

impl WordReader {
    fn new() -> Self {
        Self {
            word: PosixWord {
                is_command: true,
                ..PosixWord::default()
            },
            open_quote: None,
            is_after_backslash: false,
        }
    }

    fn take(&mut self, character: char) {
        if self.is_after_backslash {
            self.take_after_backslash(character);
            return;
        }
        match self.open_quote {
            Some(quote) => self.take_in_quotes(character, quote),
            None => self.take_outside_quotes(character),
        }
    }

    fn take_after_backslash(&mut self, character: char) {
        let is_in_quotes = self.open_quote.is_some();
        if is_in_quotes && !ESCAPED_IN_DOUBLE_QUOTES.contains(&character) {
            self.word.text.push(BACKSLASH);
        }
        self.is_after_backslash = false;
        self.add(character);
    }

    fn take_in_quotes(&mut self, character: char, quote: char) {
        if character == quote {
            self.open_quote = None;
            self.word.typed_length += 1;
            return;
        }
        if character == BACKSLASH && quote == DOUBLE_QUOTE {
            self.begin_escape();
            return;
        }
        self.add(character);
    }

    fn take_outside_quotes(&mut self, character: char) {
        match character {
            BACKSLASH => self.begin_escape(),
            SINGLE_QUOTE => self.open(character, Quoting::SingleQuotes),
            DOUBLE_QUOTE => self.open(character, Quoting::DoubleQuotes),
            _ if ends_word(character) => self.word = self.word.next_after(character),
            _ => self.add_unquoted(character),
        }
    }

    const fn begin_escape(&mut self) {
        self.is_after_backslash = true;
        self.word.typed_length += 1;
    }

    const fn open(&mut self, quote: char, quoting: Quoting) {
        if self.word.typed_length == 0 {
            self.word.quoting = quoting;
        }
        self.open_quote = Some(quote);
        self.word.typed_length += 1;
    }

    fn add_unquoted(&mut self, character: char) {
        if self.word.typed_length == 0 {
            self.word.starts_at_home = character == HOME_MARK;
        }
        self.add(character);
    }

    fn add(&mut self, character: char) {
        self.word.text.push(character);
        self.word.typed_length += 1;
    }
}

fn ends_word(character: char) -> bool {
    COMMAND_SEPARATORS.contains(&character) || OTHER_WORD_ENDS.contains(&character)
}

fn with_backslashes(text: &str) -> String {
    text.chars().fold(String::new(), |mut written, character| {
        written.extend(needs_backslash(character).then_some(BACKSLASH));
        written.push(character);
        written
    })
}

fn needs_backslash(character: char) -> bool {
    let is_usual = character.is_alphanumeric() || NEVER_SPECIAL.contains(&character);
    character.is_ascii() && !is_usual
}

fn for_double_quotes(text: &str) -> String {
    text.chars().fold(String::new(), |mut written, character| {
        if character == HISTORY_MARK {
            written.push_str(r#""'!'""#);
            return written;
        }
        let is_escaped = ESCAPED_IN_DOUBLE_QUOTES.contains(&character);
        written.extend(is_escaped.then_some(BACKSLASH));
        written.push(character);
        written
    })
}

fn in_quotes(quote: char, text: &str) -> String {
    let is_folder = text.ends_with(FOLDER_END);
    if is_folder {
        return format!("{quote}{text}");
    }
    format!("{quote}{text}{quote}")
}
