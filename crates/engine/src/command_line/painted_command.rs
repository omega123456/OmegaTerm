use std::sync::Arc;

use crate::contract::colour_roles::ColourRole;
use crate::contract::snapshot::{Cell, CellColour, CellStyle, CellWidth, SnapshotRow};
use crate::terminal::styled_text::StyledText;

const LINE_BREAK: char = '\n';
const TAB: char = '\t';
const SHOWN_TAB: &str = "    ";

#[derive(Clone, Copy, Debug)]
pub struct StyledCharacter {
    character: char,
    style: CellStyle,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CommandStart {
    pub row: usize,
    pub column: usize,
}

#[derive(Clone, Debug, Default)]
pub struct DrawnCommand {
    pub rows: Vec<Arc<SnapshotRow>>,
    pub start: Option<CommandStart>,
}

impl DrawnCommand {
    pub fn is_empty(&self) -> bool {
        let Some(start) = self.start else {
            return false;
        };
        !self
            .characters()
            .skip(self.characters_before(start))
            .any(|drawn| !is_blank(&drawn) && !is_suggestion(&drawn))
    }

    pub fn paint(&self, text: &str) -> String {
        let mut painted = StyledText::default();
        for character in self.styled(text) {
            painted.add(&shown_text(character.character), character.style);
        }
        painted.finish()
    }

    fn styled(&self, text: &str) -> Vec<StyledCharacter> {
        if let Some(start) = self.start {
            let drawn = self.characters().skip(self.characters_before(start));
            return matched(text.chars(), drawn);
        }
        let drawn: Vec<_> = self
            .characters()
            .filter(|drawn| !is_suggestion(drawn))
            .collect();
        let mut styled = matched(text.chars().rev(), drawn.into_iter().rev());
        styled.reverse();
        styled
    }

    fn characters(&self) -> impl Iterator<Item = StyledCharacter> {
        self.rows
            .iter()
            .flat_map(|row| &row.cells)
            .flat_map(characters_of)
    }

    fn characters_before(&self, start: CommandStart) -> usize {
        let rows_above = self.rows.iter().take(start.row);
        let cells_above = rows_above.flat_map(|row| &row.cells);
        let cells_beside = self
            .rows
            .get(start.row)
            .into_iter()
            .flat_map(|row| row.cells.iter().take(start.column));
        cells_above
            .chain(cells_beside)
            .flat_map(characters_of)
            .count()
    }
}

fn characters_of(cell: &Cell) -> impl Iterator<Item = StyledCharacter> {
    let is_covered = cell.width == CellWidth::CoveredByPrevious;
    let combining_characters = cell.combining_characters.as_deref().unwrap_or_default();
    let style = cell.style;
    (!is_covered)
        .then_some(cell.character)
        .into_iter()
        .chain(combining_characters.chars())
        .map(move |character| StyledCharacter { character, style })
}

fn matched(
    text: impl Iterator<Item = char>,
    drawn: impl Iterator<Item = StyledCharacter>,
) -> Vec<StyledCharacter> {
    let mut drawn = drawn.peekable();
    text.map(|character| {
        let is_skipped = |drawn: &StyledCharacter| drawn.character != character && is_blank(drawn);
        while drawn.next_if(is_skipped).is_some() {}
        let style = drawn
            .next_if(|drawn| drawn.character == character)
            .map(|drawn| drawn.style)
            .unwrap_or_default();
        StyledCharacter { character, style }
    })
    .collect()
}

const fn is_blank(drawn: &StyledCharacter) -> bool {
    drawn.character == ' '
}

fn is_suggestion(drawn: &StyledCharacter) -> bool {
    drawn.style.foreground == CellColour::Role(ColourRole::FishColorAutosuggestion)
}

fn shown_text(character: char) -> String {
    if character == LINE_BREAK {
        return "\r\n".into();
    }
    if character == TAB {
        return SHOWN_TAB.into();
    }
    if character.is_control() {
        return " ".into();
    }
    character.into()
}
