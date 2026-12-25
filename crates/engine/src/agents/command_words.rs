use crate::contract::shells::ShellId;

const PLAIN_QUOTE: char = '\'';
const COMMAND_IN_TEXT: &str = "$(";
const LINE_BREAK: char = '\n';

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CommandSyntax {
    Posix,
    PowerShell,
    Cmd,
}

impl CommandSyntax {
    pub const fn of(shell: &ShellId) -> Self {
        match shell {
            ShellId::PowerShell | ShellId::PowerShell7 => Self::PowerShell,
            ShellId::Cmd => Self::Cmd,
            ShellId::Zsh | ShellId::Bash | ShellId::Fish | ShellId::GitBash | ShellId::Wsl(_) => {
                Self::Posix
            }
        }
    }

    const fn escape(self) -> char {
        match self {
            Self::Posix => '\\',
            Self::PowerShell => '`',
            Self::Cmd => '^',
        }
    }

    const fn quotes(self) -> &'static [char] {
        match self {
            Self::Posix | Self::PowerShell => &[PLAIN_QUOTE, '"'],
            Self::Cmd => &['"'],
        }
    }

    const fn separators(self) -> &'static [&'static str] {
        match self {
            Self::Posix | Self::PowerShell => &["&&", ";"],
            Self::Cmd => &["&&", "&"],
        }
    }

    const fn too_complex_outside_quotes(self) -> &'static [char] {
        match self {
            Self::Posix => &['|', '&', '<', '>', '(', ')', '`'],
            Self::PowerShell => &['|', '&', '<', '>', '(', ')', '{', '}'],
            Self::Cmd => &['|', '<', '>', '(', ')'],
        }
    }

    fn runs_a_command(self, quoted: &str) -> bool {
        match self {
            Self::Posix => quoted.contains(COMMAND_IN_TEXT) || quoted.contains('`'),
            Self::PowerShell => quoted.contains(COMMAND_IN_TEXT),
            Self::Cmd => false,
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Word {
    pub written: String,
    pub meaning: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CommandPart {
    pub words: Vec<Word>,
    pub separator: &'static str,
}

impl CommandPart {
    pub fn written(&self) -> String {
        let words: Vec<&str> = self
            .words
            .iter()
            .map(|word| word.written.as_str())
            .collect();
        words.join(" ")
    }
}

pub fn parts_of(command: &str, syntax: CommandSyntax) -> Option<Vec<CommandPart>> {
    let command = command.trim();
    if command.contains(LINE_BREAK) {
        return None;
    }
    let mut reader = Reader {
        rest: command,
        syntax,
        word: None,
        part: CommandPart::default(),
        parts: Vec::new(),
    };
    while let Some(next) = reader.rest.chars().next() {
        reader.take(next)?;
    }
    reader.finish_part("");
    Some(reader.parts)
}

struct Reader<'text> {
    rest: &'text str,
    syntax: CommandSyntax,
    word: Option<Word>,
    part: CommandPart,
    parts: Vec<CommandPart>,
}

impl Reader<'_> {
    fn take(&mut self, next: char) -> Option<()> {
        if next.is_whitespace() {
            self.skip(next);
            self.finish_word();
            return Some(());
        }
        if self.syntax.quotes().contains(&next) {
            return self.take_quoted(next);
        }
        if next == self.syntax.escape() {
            return self.take_escaped(next);
        }
        if let Some(separator) = self.separator_ahead() {
            self.rest = self.rest.strip_prefix(separator)?;
            self.finish_part(separator);
            return Some(());
        }
        let is_too_complex = self.syntax.too_complex_outside_quotes().contains(&next);
        if is_too_complex {
            return None;
        }
        self.skip(next);
        self.word_in_progress().written.push(next);
        self.word_in_progress().meaning.push(next);
        Some(())
    }

    fn separator_ahead(&self) -> Option<&'static str> {
        self.syntax
            .separators()
            .iter()
            .copied()
            .find(|separator| self.rest.starts_with(separator))
    }

    fn take_quoted(&mut self, quote: char) -> Option<()> {
        self.skip(quote);
        let end = self.end_of_quoted(quote)?;
        let quoted = &self.rest[..end];
        let is_plain = quote == PLAIN_QUOTE;
        if !is_plain && self.syntax.runs_a_command(quoted) {
            return None;
        }
        let word = self.word.get_or_insert_default();
        word.written.push(quote);
        word.written.push_str(quoted);
        word.written.push(quote);
        word.meaning.push_str(quoted);
        self.rest = self.rest[end..].strip_prefix(quote)?;
        Some(())
    }

    fn end_of_quoted(&self, quote: char) -> Option<usize> {
        let has_escapes = quote != PLAIN_QUOTE && self.syntax != CommandSyntax::Cmd;
        let mut is_escaped = false;
        let mut closes = |character: char| {
            let is_end = character == quote && !is_escaped;
            is_escaped = has_escapes && character == self.syntax.escape() && !is_escaped;
            is_end
        };
        self.rest
            .char_indices()
            .find(|(_, character)| closes(*character))
            .map(|(position, _)| position)
    }

    fn take_escaped(&mut self, escape: char) -> Option<()> {
        self.skip(escape);
        let escaped = self.rest.chars().next()?;
        self.skip(escaped);
        let word = self.word_in_progress();
        word.written.push(escape);
        word.written.push(escaped);
        word.meaning.push(escaped);
        Some(())
    }

    fn skip(&mut self, character: char) {
        self.rest = &self.rest[character.len_utf8()..];
    }

    fn word_in_progress(&mut self) -> &mut Word {
        self.word.get_or_insert_default()
    }

    fn finish_word(&mut self) {
        self.part.words.extend(self.word.take());
    }

    fn finish_part(&mut self, separator: &'static str) {
        self.finish_word();
        let part = std::mem::take(&mut self.part);
        if part.words.is_empty() {
            return;
        }
        self.parts.push(CommandPart { separator, ..part });
    }
}
