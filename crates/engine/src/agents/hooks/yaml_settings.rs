use super::settings_list::{HookChange, ListChange, ListProblem};

const USUAL_INDENT: &str = "  ";
const ITEM_MARK: &str = "- ";
const COMMENT_MARK: char = '#';
const EMPTY_LIST: &str = "[]";
const QUOTES: [char; 2] = ['"', '\''];
const STARTS_OF_OTHER_SHAPES: [char; 3] = ['{', '[', '%'];

pub(super) fn changed_yaml(text: &str, change: &ListChange<'_>) -> Result<String, ListProblem> {
    let [outer, inner] = change.list else {
        return Err(ListProblem::OtherShape);
    };
    let item = change.entry.as_str().ok_or(ListProblem::OtherShape)?;
    let has_other_shape = text.trim_start().starts_with(STARTS_OF_OTHER_SHAPES);
    if has_other_shape {
        return Err(ListProblem::OtherShape);
    }
    let settings = YamlLines {
        lines: text.lines().map(str::to_owned).collect(),
    };
    let names = ListNames { outer, inner };
    let changed = match change.change {
        HookChange::Add => settings.with_item(&names, item)?,
        HookChange::Update => settings,
        HookChange::Remove => settings.without_item(&names, item)?,
    };
    Ok(changed.text_like(text))
}

struct ListNames<'names> {
    outer: &'names str,
    inner: &'names str,
}

struct YamlLines {
    lines: Vec<String>,
}

struct FoundList {
    line: usize,
    items: Vec<usize>,
}

impl YamlLines {
    fn with_item(mut self, names: &ListNames<'_>, item: &str) -> Result<Self, ListProblem> {
        let Some(outer) = self.block_called(names.outer, 0)? else {
            self.lines.push(format!("{}:", names.outer));
            self.lines.push(format!("{USUAL_INDENT}{}:", names.inner));
            self.lines.push(new_item(USUAL_INDENT, item));
            return Ok(self);
        };
        let Some(list) = self.list_in(outer, names.inner)? else {
            let indent = self.indent_of_children(outer);
            self.lines.insert(outer + 1, new_item(&indent, item));
            let name = format!("{indent}{}:", names.inner);
            self.lines.insert(outer + 1, name);
            return Ok(self);
        };
        if self.position_of(&list, item).is_some() {
            return Ok(self);
        }
        let indent = indent_of(&self.lines[list.line]).to_owned();
        let first_item = list.items.first().map(|line| self.lines[*line].clone());
        let added = first_item.map_or_else(
            || new_item(&indent, item),
            |first| format!("{}{ITEM_MARK}{item}", indent_of(&first)),
        );
        self.lines[list.line] = format!("{indent}{}:", names.inner);
        self.lines.insert(list.line + 1, added);
        Ok(self)
    }

    fn without_item(mut self, names: &ListNames<'_>, item: &str) -> Result<Self, ListProblem> {
        let Some(outer) = self.block_called(names.outer, 0)? else {
            return Ok(self);
        };
        let Some(list) = self.list_in(outer, names.inner)? else {
            return Ok(self);
        };
        let Some(position) = self.position_of(&list, item) else {
            return Ok(self);
        };
        self.lines.remove(position);
        if list.items.len() == 1 {
            let name = &mut self.lines[list.line];
            name.push(' ');
            name.push_str(EMPTY_LIST);
        }
        Ok(self)
    }

    fn block_called(&self, name: &str, from: usize) -> Result<Option<usize>, ListProblem> {
        let start = format!("{name}:");
        let found = (from..self.lines.len()).find(|line| self.lines[*line].starts_with(&start));
        let Some(line) = found else {
            return Ok(None);
        };
        let has_value_beside = !without_comment(&self.lines[line][start.len()..]).is_empty();
        if has_value_beside {
            return Err(ListProblem::OtherShape);
        }
        Ok(Some(line))
    }

    fn list_in(&self, outer: usize, name: &str) -> Result<Option<FoundList>, ListProblem> {
        let children = self.children_of(outer);
        let is_plain_list = children
            .first()
            .is_some_and(|line| is_item(&self.lines[*line]));
        if is_plain_list {
            return Err(ListProblem::OtherShape);
        }
        let start = format!("{}{name}:", self.indent_of_children(outer));
        let found = children
            .iter()
            .position(|line| self.lines[*line].starts_with(&start));
        let Some(position) = found else {
            return Ok(None);
        };
        let line = children[position];
        let items: Vec<usize> = children[position + 1..]
            .iter()
            .copied()
            .take_while(|child| is_item(&self.lines[*child]))
            .collect();
        let value = without_comment(&self.lines[line][start.len()..]);
        let is_usable = value.is_empty() || (value == EMPTY_LIST && items.is_empty());
        if !is_usable {
            return Err(ListProblem::OtherShape);
        }
        Ok(Some(FoundList { line, items }))
    }

    fn children_of(&self, outer: usize) -> Vec<usize> {
        let has_content = |line: &usize| !without_comment(&self.lines[*line]).is_empty();
        let belongs_to_outer = |line: &usize| {
            let text = &self.lines[*line];
            !indent_of(text).is_empty() || is_item(text)
        };
        (outer + 1..self.lines.len())
            .filter(has_content)
            .take_while(belongs_to_outer)
            .collect()
    }

    fn indent_of_children(&self, outer: usize) -> String {
        self.children_of(outer)
            .first()
            .map_or(USUAL_INDENT, |line| indent_of(&self.lines[*line]))
            .to_owned()
    }

    fn position_of(&self, list: &FoundList, item: &str) -> Option<usize> {
        list.items.iter().copied().find(|line| {
            let text = self.lines[*line].trim_start().trim_start_matches(ITEM_MARK);
            without_comment(text).trim_matches(QUOTES) == item
        })
    }

    fn text_like(&self, before: &str) -> String {
        let text = self.lines.join("\n");
        let must_end_without_break = !before.is_empty() && !before.ends_with('\n');
        if must_end_without_break || text.is_empty() {
            return text;
        }
        text + "\n"
    }
}

fn new_item(indent: &str, item: &str) -> String {
    format!("{indent}{USUAL_INDENT}{ITEM_MARK}{item}")
}

fn indent_of(line: &str) -> &str {
    let content = line.trim_start_matches(' ');
    &line[..line.len() - content.len()]
}

fn is_item(line: &str) -> bool {
    line.trim_start().starts_with(ITEM_MARK)
}

fn without_comment(text: &str) -> &str {
    let trimmed = text.trim();
    if trimmed.starts_with(COMMENT_MARK) {
        return "";
    }
    trimmed
        .split_once(" #")
        .map_or(trimmed, |(before, _)| before.trim_end())
}
