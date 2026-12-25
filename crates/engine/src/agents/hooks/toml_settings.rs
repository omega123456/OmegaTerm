use toml_edit::{ArrayOfTables, DocumentMut, Item, Table};

use super::settings_list::{HookChange, ListChange, ListProblem};

pub(super) fn changed_toml(text: &str, change: &ListChange<'_>) -> Result<String, ListProblem> {
    let mut settings: DocumentMut = text.parse().map_err(|_| ListProblem::Damaged)?;
    let [name] = change.list else {
        return Err(ListProblem::OtherShape);
    };
    let wanted = wanted_table(change)?;
    let mut tables = existing_tables(settings.get(name))?;
    let is_own = |table: &Table| change.text.is_in(&table.to_string());
    let has_own_table = tables.iter().any(is_own);
    match change.change {
        HookChange::Add if !has_own_table => tables.push(wanted),
        HookChange::Add | HookChange::Update => {
            let own_tables = tables.iter_mut().filter(|table| is_own(table));
            own_tables.for_each(|table| bring_up_to_date(table, &wanted));
        }
        HookChange::Remove => tables.retain(|table| !is_own(table)),
    }
    let is_unchanged = change.change != HookChange::Add && !has_own_table;
    if is_unchanged {
        return Ok(text.into());
    }
    settings.insert(name, Item::ArrayOfTables(tables));
    Ok(without_empty_list(settings, name).to_string())
}

fn wanted_table(change: &ListChange<'_>) -> Result<Table, ListProblem> {
    toml_edit::ser::to_document(change.entry)
        .map(|document| document.as_table().clone())
        .map_err(|_| ListProblem::OtherShape)
}

fn existing_tables(item: Option<&Item>) -> Result<ArrayOfTables, ListProblem> {
    let Some(item) = item else {
        return Ok(ArrayOfTables::new());
    };
    let is_empty_list = item.as_array().is_some_and(toml_edit::Array::is_empty);
    if is_empty_list {
        return Ok(ArrayOfTables::new());
    }
    item.as_array_of_tables()
        .cloned()
        .ok_or(ListProblem::OtherShape)
}

fn bring_up_to_date(table: &mut Table, wanted: &Table) {
    for (name, item) in wanted {
        table.insert(name, item.clone());
    }
}

fn without_empty_list(mut settings: DocumentMut, name: &str) -> DocumentMut {
    let is_empty = settings
        .get(name)
        .and_then(Item::as_array_of_tables)
        .is_some_and(ArrayOfTables::is_empty);
    if is_empty {
        settings.remove(name);
    }
    settings
}
