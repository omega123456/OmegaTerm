use gpui::{Hsla, Window, fill};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::ColourPalette;
use omegaterm_engine::contract::snapshot::{
    CellColour, CellRange, PaneSnapshot, SearchResults, SnapshotRow, TextArea,
};

use super::cell_colours::role_colour;
use super::grid::{RowSpan, TextGrid};

const OTHER_MATCH_OPACITY: f32 = 0.35;

#[derive(Clone, Debug, PartialEq)]
pub struct Highlight {
    pub spans: Vec<RowSpan>,
    pub colour: Hsla,
}

pub struct RecolouredRow {
    pub row: usize,
    pub content: SnapshotRow,
}

pub fn highlights(
    snapshot: &PaneSnapshot,
    grid: &TextGrid,
    palette: &ColourPalette,
) -> Vec<Highlight> {
    let match_colour = role_colour(palette, ColourRole::AgentNeedsYou);
    let highlight = |range: CellRange, colour: Hsla| Highlight {
        spans: grid.spans(range),
        colour,
    };
    let no_results = SearchResults::default();
    let search = snapshot.search.as_ref().unwrap_or(&no_results);
    let other_matches = search
        .visible_matches
        .iter()
        .filter(|found| Some(**found) != search.current_match)
        .map(|found| highlight(*found, match_colour.opacity(OTHER_MATCH_OPACITY)));
    let current_match = search
        .current_match
        .map(|found| highlight(found, match_colour));
    let selection = snapshot
        .selection
        .map(|range| highlight(range, role_colour(palette, ColourRole::Selection)));
    other_matches
        .chain(current_match)
        .chain(selection)
        .collect()
}

pub fn rows_of_current_match(snapshot: &PaneSnapshot, grid: &TextGrid) -> Vec<RecolouredRow> {
    let current_match = snapshot
        .search
        .as_ref()
        .and_then(|search| search.current_match)
        .filter(|found| found.first.area == TextArea::Output);
    let spans = current_match.map_or_else(Vec::new, |found| grid.spans(found));
    spans
        .into_iter()
        .filter_map(|span| recoloured_row(snapshot, &span))
        .collect()
}

fn recoloured_row(snapshot: &PaneSnapshot, span: &RowSpan) -> Option<RecolouredRow> {
    let mut content = SnapshotRow::clone(snapshot.output_rows.get(span.row)?);
    for cell in content.cells.get_mut(span.columns.clone())? {
        cell.style.foreground = CellColour::Role(ColourRole::Background);
        cell.style.is_faint = false;
    }
    Some(RecolouredRow {
        row: span.row,
        content,
    })
}

pub fn paint(highlights: &[Highlight], grid: &TextGrid, window: &mut Window) {
    for highlight in highlights {
        for span in &highlight.spans {
            window.paint_quad(fill(grid.cells(span), highlight.colour));
        }
    }
}
