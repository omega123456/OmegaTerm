use std::collections::HashSet;

use crate::contract::project_commands::{SourceNotice, SourceNoticeKind};

use super::safety::{escape_control_characters, is_safe_command_name};

const IMPORTS_MESSAGE: &str = "It imports other files. Some commands may be missing.";
const MODULES_MESSAGE: &str = "It uses modules. Some commands may be missing.";
const AMBIGUOUS_MESSAGE: &str = "Some recipes use syntax omegaTerm doesn't read and were skipped.";
const SKIPPED_KEYWORDS: [&str; 4] = ["set", "alias", "export", "unexport"];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct JustRecipe {
    pub name: String,
    pub is_safe_name: bool,
    pub description: Option<String>,
    pub required_arguments: Vec<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ParsedJustfile {
    pub recipes: Vec<JustRecipe>,
    pub notices: Vec<SourceNotice>,
}

#[derive(Default)]
struct ReaderState {
    comment: Option<String>,
    doc_attribute: Option<String>,
    is_private: bool,
    in_recipe_body: bool,
    has_imports: bool,
    has_modules: bool,
    has_ambiguous: bool,
    seen: HashSet<String>,
    recipes: Vec<JustRecipe>,
}

impl ReaderState {
    fn clear_metadata(&mut self) {
        self.comment = None;
        self.doc_attribute = None;
        self.is_private = false;
    }

    fn take_description(&mut self) -> Option<String> {
        let description = self.doc_attribute.take().or_else(|| self.comment.take());
        self.is_private = false;
        description.map(|text| escape_control_characters(&text))
    }

    fn finish(self) -> ParsedJustfile {
        let mut notices = Vec::new();
        if self.has_imports {
            notices.push(SourceNotice {
                kind: SourceNoticeKind::Partial,
                message: IMPORTS_MESSAGE.into(),
            });
        }
        if self.has_modules {
            notices.push(SourceNotice {
                kind: SourceNoticeKind::Partial,
                message: MODULES_MESSAGE.into(),
            });
        }
        if self.has_ambiguous {
            notices.push(SourceNotice {
                kind: SourceNoticeKind::Partial,
                message: AMBIGUOUS_MESSAGE.into(),
            });
        }
        ParsedJustfile {
            recipes: self.recipes,
            notices,
        }
    }
}

pub fn parse_justfile(text: &str) -> ParsedJustfile {
    let mut state = ReaderState::default();
    for raw_line in text.lines() {
        process_line(raw_line, &mut state);
    }
    state.finish()
}

fn process_line(raw_line: &str, state: &mut ReaderState) {
    let line = raw_line.trim_end_matches('\r');
    if line.trim().is_empty() {
        state.clear_metadata();
        return;
    }
    if starts_with_indentation(line) {
        state.in_recipe_body = true;
        return;
    }
    state.in_recipe_body = false;
    let trimmed = line.trim_start();
    if let Some(comment) = trimmed.strip_prefix('#') {
        record_comment(comment, state);
        return;
    }
    if trimmed.starts_with('[') && trimmed.ends_with(']') {
        record_attribute(trimmed, state);
        return;
    }
    process_statement(trimmed, state);
}

fn starts_with_indentation(line: &str) -> bool {
    line.starts_with(' ') || line.starts_with('\t')
}

fn record_comment(comment: &str, state: &mut ReaderState) {
    let text = comment.trim();
    if text.starts_with('!') || text.is_empty() {
        state.comment = None;
        return;
    }
    state.comment = Some(text.to_owned());
}

fn record_attribute(line: &str, state: &mut ReaderState) {
    let inner = line
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap_or_default();
    for attribute in inner.split(',') {
        let item = attribute.trim();
        if item == "private" {
            state.is_private = true;
        }
        if let Some(doc) = parse_doc_attribute(item) {
            state.doc_attribute = Some(doc);
        }
    }
}

fn parse_doc_attribute(attribute: &str) -> Option<String> {
    let rest = attribute.strip_prefix("doc")?.trim();
    if rest.is_empty() {
        return None;
    }
    let inside = rest
        .strip_prefix('(')
        .and_then(|text| text.strip_suffix(')'))
        .or_else(|| rest.strip_prefix(':'))?
        .trim();
    unquote_literal(inside)
}

fn process_statement(line: &str, state: &mut ReaderState) {
    if is_directive(line, "import") {
        state.has_imports = true;
        state.clear_metadata();
        return;
    }
    if is_directive(line, "mod") {
        state.has_modules = true;
        state.clear_metadata();
        return;
    }
    if is_non_recipe_statement(line) {
        state.clear_metadata();
        return;
    }
    parse_recipe_line(line, state);
}

fn is_directive(line: &str, keyword: &str) -> bool {
    let Some(rest) = line.strip_prefix(keyword) else {
        return false;
    };
    let rest = rest.strip_prefix('?').unwrap_or(rest);
    rest.starts_with(' ') || rest.starts_with('\t')
}

fn is_non_recipe_statement(line: &str) -> bool {
    if is_assignment_line(line) {
        return true;
    }
    let first = line.split_whitespace().next().unwrap_or_default();
    SKIPPED_KEYWORDS.contains(&first)
}

fn is_assignment_line(line: &str) -> bool {
    let Some(colon_pos) = find_unquoted_colon(line) else {
        return true;
    };
    line[colon_pos..].starts_with(":=")
}

fn parse_recipe_line(line: &str, state: &mut ReaderState) {
    let Some(colon_pos) = find_unquoted_colon(line) else {
        state.clear_metadata();
        return;
    };
    let header = line[..colon_pos].trim();
    let header = header.strip_prefix('@').unwrap_or(header).trim();
    let Some(parsed) = parse_recipe_header(header) else {
        state.has_ambiguous = true;
        state.clear_metadata();
        return;
    };
    let is_private = state.is_private || parsed.name.starts_with('_');
    let description = state.take_description();
    if is_private || !state.seen.insert(parsed.name.clone()) {
        return;
    }
    let is_safe_name = is_safe_command_name(&parsed.name);
    state.recipes.push(JustRecipe {
        name: displayed_name(&parsed.name, is_safe_name),
        is_safe_name,
        description,
        required_arguments: parsed.required_arguments,
    });
}

struct ParsedHeader {
    name: String,
    required_arguments: Vec<String>,
}

fn parse_recipe_header(header: &str) -> Option<ParsedHeader> {
    if header.contains('`') || header.contains('$') && header.contains("$(") {
        return None;
    }
    let tokens = split_header_tokens(header)?;
    let (name, parameter_tokens) = tokens.split_first()?;
    if name.is_empty() || name.contains('=') {
        return None;
    }
    let required_arguments = extract_required_arguments(parameter_tokens)?;
    Some(ParsedHeader {
        name: name.clone(),
        required_arguments,
    })
}

fn extract_required_arguments(tokens: &[String]) -> Option<Vec<String>> {
    let mut required = Vec::new();
    for token in tokens {
        if token.contains('(') || token.contains(')') {
            return None;
        }
        let has_default = token.contains('=');
        let is_optional_variadic = token.starts_with('*');
        let raw_name = token
            .split('=')
            .next()
            .unwrap_or_default()
            .trim_start_matches(['*', '+', '$']);
        if raw_name.is_empty() || !is_parameter_name(raw_name) {
            return None;
        }
        if !has_default && !is_optional_variadic {
            required.push(escape_control_characters(raw_name));
        }
    }
    Some(required)
}

fn is_parameter_name(name: &str) -> bool {
    let mut characters = name.chars();
    let Some(first) = characters.next() else {
        return false;
    };
    let valid_first = first.is_ascii_alphabetic() || first == '_';
    let valid_rest = characters
        .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'));
    valid_first && valid_rest
}

fn split_header_tokens(header: &str) -> Option<Vec<String>> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    for character in header.chars() {
        if let Some(open) = quote {
            current.push(character);
            quote = (character != open).then_some(open);
            continue;
        }
        if matches!(character, '\'' | '"') {
            quote = Some(character);
            current.push(character);
            continue;
        }
        if character.is_whitespace() {
            flush_token(&mut tokens, &mut current);
            continue;
        }
        current.push(character);
    }
    if quote.is_some() {
        return None;
    }
    flush_token(&mut tokens, &mut current);
    Some(tokens)
}

fn flush_token(tokens: &mut Vec<String>, current: &mut String) {
    if !current.is_empty() {
        tokens.push(std::mem::take(current));
    }
}

fn find_unquoted_colon(line: &str) -> Option<usize> {
    let mut quote: Option<char> = None;
    for (position, character) in line.char_indices() {
        if let Some(open) = quote {
            quote = (character != open).then_some(open);
            continue;
        }
        if matches!(character, '\'' | '"') {
            quote = Some(character);
            continue;
        }
        if character == '#' {
            return None;
        }
        if character == ':' {
            return Some(position);
        }
    }
    None
}

fn unquote_literal(text: &str) -> Option<String> {
    let inner = text
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .or_else(|| {
            text.strip_prefix('\'')
                .and_then(|rest| rest.strip_suffix('\''))
        })?;
    Some(inner.to_owned())
}

fn displayed_name(name: &str, is_safe_name: bool) -> String {
    if is_safe_name {
        return name.to_owned();
    }
    escape_control_characters(name)
}
