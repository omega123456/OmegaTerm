use crate::agents::command_words::{CommandPart, CommandSyntax, parts_of};
use crate::terminal::messages::Message;

const PROGRAM: &str = "ssh";
const REPEATED_OPTIONS: [char; 2] = ['l', 'p'];
const OPTION_START: char = '-';
const START_OF_POWER_SHELL_LIST: char = '@';
const CHARACTERS_WITH_CHANGING_MEANING: [char; 5] = ['$', '*', '?', '[', '!'];
const PLAIN_MARKS: [char; 3] = ['.', '_', '-'];

#[derive(Clone, Copy, Debug)]
pub struct TypedCommand<'session> {
    pub text: &'session str,
    pub syntax: CommandSyntax,
}

impl TypedCommand<'_> {
    fn plain_call(&self) -> Option<CommandPart> {
        if self.text.chars().any(may_change_its_meaning) {
            return None;
        }
        let mut parts = parts_of(self.text, self.syntax)?.into_iter();
        let call = parts.next().filter(is_call_of_ssh)?;
        let is_only_command = parts.next().is_none();
        let has_list = self.syntax == CommandSyntax::PowerShell && has_list_of_arguments(&call);
        (is_only_command && !has_list).then_some(call)
    }
}

fn may_change_its_meaning(character: char) -> bool {
    character.is_control() || CHARACTERS_WITH_CHANGING_MEANING.contains(&character)
}

fn is_call_of_ssh(part: &CommandPart) -> bool {
    part.words
        .first()
        .is_some_and(|word| word.written == PROGRAM)
}

fn has_list_of_arguments(call: &CommandPart) -> bool {
    call.words
        .iter()
        .any(|word| word.written.starts_with(START_OF_POWER_SHELL_LIST))
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnnouncedLogin {
    name: String,
    port: String,
    user: String,
    option_letters: Option<String>,
}

impl AnnouncedLogin {
    pub fn read(message: &Message) -> Option<Self> {
        let mut values = message.values().into_iter().skip(1);
        let name = values.next()?;
        let _host = values.next()?;
        Some(Self {
            name,
            port: values.next()?,
            user: values.next()?,
            option_letters: values.next(),
        })
    }

    pub fn command_to_repeat(&self, typed: Option<TypedCommand<'_>>) -> Option<String> {
        typed
            .filter(|typed| self.comes_from(typed))
            .map(|typed| typed.text.into())
            .or_else(|| self.built_command())
    }

    fn comes_from(&self, typed: &TypedCommand<'_>) -> bool {
        let Some(call) = typed.plain_call() else {
            return false;
        };
        let options = typed_options(&call);
        let mut announced = self
            .option_letters
            .iter()
            .flat_map(|letters| letters.chars());
        announced.all(|letter| options.contains(letter))
    }

    fn built_command(&self) -> Option<String> {
        let mut letters = self.option_letters.as_ref()?.chars();
        let has_only_repeated_options = letters.all(|letter| REPEATED_OPTIONS.contains(&letter));
        let is_plain = is_plain_name(&self.name) && is_user(&self.user) && is_port(&self.port);
        (has_only_repeated_options && is_plain)
            .then(|| format!("{PROGRAM} -l {} -p {} {}", self.user, self.port, self.name))
    }
}

fn typed_options(call: &CommandPart) -> String {
    call.words
        .iter()
        .map(|word| word.meaning.as_str())
        .filter(|word| word.starts_with(OPTION_START))
        .collect()
}

fn is_plain_name(name: &str) -> bool {
    let has_only_plain_characters = name
        .chars()
        .all(|character| character.is_ascii_alphanumeric() || PLAIN_MARKS.contains(&character));
    has_only_plain_characters && !name.is_empty() && !name.starts_with(OPTION_START)
}

fn is_user(name: &str) -> bool {
    let reads_as_a_number = name.starts_with(|first: char| first.is_ascii_digit() || first == '.');
    is_plain_name(name) && !reads_as_a_number
}

fn is_port(port: &str) -> bool {
    port.parse::<u16>()
        .is_ok_and(|number| number.to_string() == port)
}
