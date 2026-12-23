use gpui::{Context, CursorStyle, Pixels, Point};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::snapshot::{Cell, CellWidth};

use super::cell_colours::role_of;
use super::messages::PaneMessage;
use super::pane::TerminalPane;

const BLANK: char = ' ';

impl TerminalPane {
    pub(super) fn choose_pointed_colour(&self, cx: &mut Context<Self>) {
        let position = self.pointer.position;
        if let Some(role) = position.and_then(|at| self.colour_role_at(at)) {
            cx.emit(PaneMessage::ColourRoleChosen(role));
        }
    }

    pub fn colour_role_at(&self, position: Point<Pixels>) -> Option<ColourRole> {
        let Some(cell) = self.cell_at(position) else {
            return Some(ColourRole::Background);
        };
        if shows_text(cell) {
            return role_of(cell.style.foreground);
        }
        role_of(cell.style.background)
    }

    fn cell_at(&self, position: Point<Pixels>) -> Option<&Cell> {
        let grid = self.drawing.grid.as_ref()?;
        if !grid.bounds.contains(&position) {
            return None;
        }
        let place = grid.place_at(position);
        let cells = &self.snapshot_row(place)?.cells;
        let cell = cells.get(place.column)?;
        if cell.width == CellWidth::CoveredByPrevious {
            return cells.get(place.column.saturating_sub(1));
        }
        Some(cell)
    }

    pub(super) fn pointer_style_while_picking(&self) -> CursorStyle {
        if self.is_on_word_with_a_role() && !self.pointer.is_selecting_text() {
            return CursorStyle::PointingHand;
        }
        CursorStyle::IBeam
    }

    fn is_on_word_with_a_role(&self) -> bool {
        let cell = self.pointer.position.and_then(|at| self.cell_at(at));
        cell.filter(|cell| shows_text(cell))
            .and_then(|cell| role_of(cell.style.foreground))
            .is_some()
    }
}

fn shows_text(cell: &Cell) -> bool {
    cell.character != BLANK || cell.style.underline.is_some()
}
