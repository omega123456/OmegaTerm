use toml_edit::{DocumentMut, Item};

use crate::contract::project_commands::{SourceNotice, SourceNoticeKind};

use super::safety::{escape_control_characters, is_safe_command_name};

const UNREADABLE_MESSAGE: &str = "This file has a mistake in it and can't be read.";
const UNSUPPORTED_ALIAS_MESSAGE: &str = "Some aliases use a format omegaTerm can't read.";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CargoAlias {
    pub name: String,
    pub is_safe_name: bool,
    pub body: String,
    pub definition: String,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ParsedCargoConfig {
    pub aliases: Vec<CargoAlias>,
    pub notices: Vec<SourceNotice>,
}

pub fn parse_cargo_config(text: &str) -> ParsedCargoConfig {
    let Ok(document) = text.parse::<DocumentMut>() else {
        return ParsedCargoConfig {
            notices: vec![SourceNotice {
                kind: SourceNoticeKind::Unreadable,
                message: UNREADABLE_MESSAGE.into(),
            }],
            ..ParsedCargoConfig::default()
        };
    };
    let Some(alias_item) = document.get("alias") else {
        return ParsedCargoConfig::default();
    };
    let Some(table) = alias_item.as_table_like() else {
        return ParsedCargoConfig {
            notices: vec![SourceNotice {
                kind: SourceNoticeKind::Partial,
                message: UNSUPPORTED_ALIAS_MESSAGE.into(),
            }],
            ..ParsedCargoConfig::default()
        };
    };
    collect_aliases(table)
}

fn collect_aliases(table: &dyn toml_edit::TableLike) -> ParsedCargoConfig {
    let mut parsed = ParsedCargoConfig::default();
    let mut had_unsupported = false;
    for (name, value) in table.iter() {
        let Some(body) = alias_body(value) else {
            had_unsupported = true;
            continue;
        };
        let is_safe_name = is_safe_command_name(name);
        let safe_body = escape_control_characters(&body);
        parsed.aliases.push(CargoAlias {
            name: displayed_name(name, is_safe_name),
            is_safe_name,
            definition: format!("cargo {safe_body}"),
            body: safe_body,
        });
    }
    if had_unsupported {
        parsed.notices.push(SourceNotice {
            kind: SourceNoticeKind::Partial,
            message: UNSUPPORTED_ALIAS_MESSAGE.into(),
        });
    }
    parsed
}

fn alias_body(item: &Item) -> Option<String> {
    if let Some(text) = item.as_str() {
        return Some(text.to_owned());
    }
    let array = item.as_array()?;
    let mut parts = Vec::with_capacity(array.len());
    for element in array.iter() {
        parts.push(element.as_str()?);
    }
    (!parts.is_empty()).then(|| parts.join(" "))
}

fn displayed_name(name: &str, is_safe_name: bool) -> String {
    if is_safe_name {
        return name.to_owned();
    }
    escape_control_characters(name)
}
