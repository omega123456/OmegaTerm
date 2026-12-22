use alacritty_terminal::index::{Point, Side};
use alacritty_terminal::selection::{Selection, SelectionRange, SelectionType};

use super::emulator::Emulator;
use crate::contract::requests::SelectionUnit;

pub fn start(emulator: &mut Emulator, point: Point, unit: SelectionUnit) {
    let selection = Selection::new(selection_type(unit), point, Side::Left);
    emulator.term_mut().selection = Some(selection);
}

pub fn extend(emulator: &mut Emulator, point: Point) {
    let Some(selection) = &mut emulator.term_mut().selection else {
        return;
    };
    selection.update(point, Side::Right);
    selection.include_all();
}

pub fn clear(emulator: &mut Emulator) {
    emulator.term_mut().selection = None;
}

pub fn text(emulator: &Emulator) -> Option<String> {
    emulator
        .term()
        .selection_to_string()
        .filter(|text| !text.is_empty())
}

pub fn range(emulator: &Emulator) -> Option<SelectionRange> {
    let selection = emulator.term().selection.as_ref()?;
    selection.to_range(emulator.term())
}

const fn selection_type(unit: SelectionUnit) -> SelectionType {
    match unit {
        SelectionUnit::Character => SelectionType::Simple,
        SelectionUnit::Word => SelectionType::Semantic,
        SelectionUnit::Line => SelectionType::Lines,
    }
}
