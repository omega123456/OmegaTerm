use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::snapshot::{Cell, CellColour, CellWidth, PaneSize, PaneSnapshot};

#[test]
fn an_empty_cell_uses_the_theme_colours() {
    let cell = Cell::default();

    assert_eq!(cell.character, ' ');
    assert_eq!(cell.width, CellWidth::Single);
    assert_eq!(
        cell.style.foreground,
        CellColour::Role(ColourRole::Foreground)
    );
    assert_eq!(
        cell.style.background,
        CellColour::Role(ColourRole::Background)
    );
}

#[test]
fn a_plain_pane_has_no_command_line() {
    let snapshot = PaneSnapshot::default();

    assert_eq!(snapshot.command_line, None);
    assert_eq!(snapshot.size, PaneSize::default());
    assert_eq!(
        PaneSize::SMALLEST,
        PaneSize {
            columns: 20,
            rows: 5
        }
    );
}
