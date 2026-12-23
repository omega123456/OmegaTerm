use std::ops::Range;

use omegaterm_engine::contract::snapshot::{
    Cell, CellStyle, CellWidth, SnapshotRow, Underline, UnderlineShape,
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

const WIDE_COLUMNS: usize = 2;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Composition {
    pub text: String,
    pub selected: Range<usize>,
}

impl Composition {
    pub fn new(text: &str, selected: Option<Range<usize>>) -> Option<Self> {
        let end = length_in_utf16(text);
        (!text.is_empty()).then(|| Self {
            text: text.into(),
            selected: selected.unwrap_or(end..end),
        })
    }

    pub fn length(&self) -> usize {
        length_in_utf16(&self.text)
    }

    pub fn text_in(&self, range: Range<usize>) -> Option<String> {
        let units: Vec<u16> = self.text.encode_utf16().collect();
        String::from_utf16(units.get(range)?).ok()
    }

    pub fn columns_before(&self, position: usize) -> usize {
        self.text_in(0..position.min(self.length()))
            .map_or(0, |text| text.width())
    }

    pub fn columns_before_cursor(&self) -> usize {
        self.columns_before(self.selected.end)
    }

    pub fn row(&self) -> SnapshotRow {
        let style = CellStyle {
            underline: Some(Underline {
                shape: UnderlineShape::Single,
                colour: None,
            }),
            ..CellStyle::default()
        };
        SnapshotRow {
            cells: self
                .text
                .chars()
                .flat_map(|character| cells_of(character, style))
                .collect(),
            continues_on_next_row: false,
        }
    }
}

fn length_in_utf16(text: &str) -> usize {
    text.encode_utf16().count()
}

fn cells_of(character: char, style: CellStyle) -> Vec<Cell> {
    let is_wide = character.width() == Some(WIDE_COLUMNS);
    let cell = |character, width| Cell {
        character,
        combining_characters: None,
        width,
        style,
    };
    if !is_wide {
        return vec![cell(character, CellWidth::Single)];
    }
    vec![
        cell(character, CellWidth::Double),
        cell(' ', CellWidth::CoveredByPrevious),
    ]
}
