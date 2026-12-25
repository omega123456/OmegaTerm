use jsonc_parser::ParseOptions;
use jsonc_parser::cst::{CstArray, CstInputValue, CstNode, CstObject, CstObjectProp, CstRootNode};
use serde_json::Value;

use super::settings_list::{HookChange, ListChange, ListProblem};

const JSON_WITH_COMMENTS: ParseOptions = ParseOptions {
    allow_comments: true,
    allow_trailing_commas: true,
    allow_loose_object_property_names: false,
    allow_missing_commas: false,
    allow_single_quoted_strings: false,
    allow_hexadecimal_numbers: false,
    allow_unary_plus_numbers: false,
    allow_bare_decimal_point_numbers: false,
    allow_non_finite_numbers: false,
    allow_extended_string_escapes: false,
};

pub(super) fn changed_json(text: &str, change: &ListChange<'_>) -> Result<String, ListProblem> {
    let root = CstRootNode::parse(text, &JSON_WITH_COMMENTS).map_err(|_| ListProblem::Damaged)?;
    let settings = root
        .object_value_or_create()
        .ok_or(ListProblem::OtherShape)?;
    let list = existing_list(&settings, change.list)?;
    let own_entries = list.as_ref().map_or_else(Vec::new, |list| {
        let entries = list.elements().into_iter();
        entries.filter(|entry| is_own(entry, change)).collect()
    });
    match change.change {
        HookChange::Add if own_entries.is_empty() => {
            list_to_fill(&settings, change.list)?.append(input_value(change.entry));
        }
        HookChange::Add | HookChange::Update => {
            for entry in own_entries {
                bring_up_to_date(entry, change.entry);
            }
        }
        HookChange::Remove if own_entries.is_empty() => {}
        HookChange::Remove => {
            own_entries.into_iter().for_each(CstNode::remove);
            remove_empty_parts(&settings, change.list);
        }
    }
    Ok(root.to_string())
}

fn is_own(entry: &CstNode, change: &ListChange<'_>) -> bool {
    entry
        .to_serde_value()
        .is_some_and(|entry| change.is_own(&entry))
}

fn bring_up_to_date(entry: CstNode, wanted: &Value) {
    if entry.to_serde_value().as_ref() == Some(wanted) {
        return;
    }
    if let Some(entry) = entry.as_object() {
        entry.replace_with(input_value(wanted));
    }
}

fn existing_list(object: &CstObject, list: &[String]) -> Result<Option<CstArray>, ListProblem> {
    let [name, deeper @ ..] = list else {
        return Err(ListProblem::OtherShape);
    };
    let Some(property) = object.get(name) else {
        return Ok(None);
    };
    if deeper.is_empty() {
        let list = property.array_value().ok_or(ListProblem::OtherShape)?;
        return Ok(Some(list));
    }
    let inner = property.object_value().ok_or(ListProblem::OtherShape)?;
    existing_list(&inner, deeper)
}

fn list_to_fill(object: &CstObject, list: &[String]) -> Result<CstArray, ListProblem> {
    let [name, deeper @ ..] = list else {
        return Err(ListProblem::OtherShape);
    };
    if deeper.is_empty() {
        return object
            .array_value_or_create(name)
            .ok_or(ListProblem::OtherShape);
    }
    let inner = object
        .object_value_or_create(name)
        .ok_or(ListProblem::OtherShape)?;
    list_to_fill(&inner, deeper)
}

fn remove_empty_parts(object: &CstObject, list: &[String]) {
    let [name, deeper @ ..] = list else {
        return;
    };
    let Some(property) = object.get(name) else {
        return;
    };
    if let Some(inner) = property.object_value() {
        remove_empty_parts(&inner, deeper);
    }
    if is_empty(&property) {
        property.remove();
    }
}

fn is_empty(property: &CstObjectProp) -> bool {
    match property.to_serde_value() {
        Some(Value::Array(list)) => list.is_empty(),
        Some(Value::Object(object)) => object.is_empty(),
        _ => false,
    }
}

fn input_value(value: &Value) -> CstInputValue {
    match value {
        Value::Null => CstInputValue::Null,
        Value::Bool(value) => CstInputValue::Bool(*value),
        Value::Number(number) => CstInputValue::Number(number.to_string()),
        Value::String(text) => CstInputValue::String(text.clone()),
        Value::Array(values) => CstInputValue::Array(values.iter().map(input_value).collect()),
        Value::Object(properties) => {
            let properties = properties.iter();
            let input = properties.map(|(name, value)| (name.clone(), input_value(value)));
            CstInputValue::Object(input.collect())
        }
    }
}
