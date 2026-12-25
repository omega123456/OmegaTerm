use std::sync::Arc;

use gpui::{InputHandler as _, px};
use omegaterm_app::terminal_pane::text_input::PaneTextInput;
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::Colour;
use omegaterm_engine::contract::snapshot::{
    Cell, CellColour, CellStyle, PaneSnapshot, SnapshotRow, Underline, UnderlineShape,
};

use super::pane_picture::PanePicture;
use super::snapshots::{cursor_at, output, output_and_command_line, row_of, styled_cells};
use crate::support::assert_matches_accepted;

const COLOURS: [ColourRole; 16] = [
    ColourRole::Black,
    ColourRole::Red,
    ColourRole::Green,
    ColourRole::Yellow,
    ColourRole::Blue,
    ColourRole::Magenta,
    ColourRole::Cyan,
    ColourRole::White,
    ColourRole::BrightBlack,
    ColourRole::BrightRed,
    ColourRole::BrightGreen,
    ColourRole::BrightYellow,
    ColourRole::BrightBlue,
    ColourRole::BrightMagenta,
    ColourRole::BrightCyan,
    ColourRole::BrightWhite,
];
const UNDERLINES: [(&str, UnderlineShape); 5] = [
    ("single", UnderlineShape::Single),
    ("double", UnderlineShape::Double),
    ("curly", UnderlineShape::Curly),
    ("dotted", UnderlineShape::Dotted),
    ("dashed", UnderlineShape::Dashed),
];

fn coloured(foreground: CellColour, background: CellColour) -> CellStyle {
    CellStyle {
        foreground,
        background,
        ..CellStyle::default()
    }
}

fn row_with(parts: impl Iterator<Item = Vec<Cell>>) -> Arc<SnapshotRow> {
    row_of(parts.flatten().collect())
}

fn sixteen_colours() -> [Arc<SnapshotRow>; 2] {
    let background = CellColour::Role(ColourRole::Background);
    let words =
        COLOURS.map(|role| styled_cells("abc", coloured(CellColour::Role(role), background)));
    let blocks =
        COLOURS.map(|role| styled_cells(" x ", coloured(background, CellColour::Role(role))));
    [row_with(words.into_iter()), row_with(blocks.into_iter())]
}

fn many_colours() -> [Arc<SnapshotRow>; 2] {
    let ink = CellColour::Role(ColourRole::Foreground);
    let cube = (16..64).map(|number| styled_cells(" ", coloured(ink, CellColour::Indexed(number))));
    let shades = (0..48).map(|step| {
        let colour = Colour {
            red: 255 - step * 5,
            green: step * 5,
            blue: 128,
        };
        styled_cells(" ", coloured(ink, CellColour::Exact(colour)))
    });
    [row_with(cube), row_with(shades)]
}

fn styles() -> Arc<SnapshotRow> {
    let usual = CellStyle::default();
    let bold = CellStyle {
        is_bold: true,
        ..usual
    };
    let italic = CellStyle {
        is_italic: true,
        ..usual
    };
    let faint = CellStyle {
        is_faint: true,
        ..usual
    };
    let struck_through = CellStyle {
        is_struck_through: true,
        ..usual
    };
    let words = [
        styled_cells("usual ", usual),
        styled_cells("bold ", bold),
        styled_cells("italic ", italic),
        styled_cells("faint ", faint),
        styled_cells("struck", struck_through),
        styled_cells(" ligatures -> => !=", usual),
    ];
    row_with(words.into_iter())
}

fn underlines(colour: Option<CellColour>) -> Arc<SnapshotRow> {
    let words = UNDERLINES.map(|(name, shape)| {
        let underlined = CellStyle {
            underline: Some(Underline { shape, colour }),
            ..CellStyle::default()
        };
        let mut cells = styled_cells(name, underlined);
        cells.extend(styled_cells("  ", CellStyle::default()));
        cells
    });
    row_with(words.into_iter())
}

fn screen_of(output_rows: Vec<Arc<SnapshotRow>>) -> PaneSnapshot {
    PaneSnapshot {
        output_rows,
        ..output(&[])
    }
}

#[test]
fn colours_and_styles() {
    let mut rows = Vec::from(sixteen_colours());
    rows.extend(many_colours());
    rows.push(styles());
    rows.push(underlines(None));
    rows.push(underlines(Some(CellColour::Role(ColourRole::Red))));

    let picture = PanePicture::new(px(168.0), screen_of(rows)).take();

    assert_matches_accepted("pane_colours_and_styles", &picture);
}

#[test]
fn box_characters_join() {
    let snapshot = output(&[
        "┌──────┬──────┐ ╔══════╦══════╗ ╭──────╮",
        "│ thin │ line │ ║ two  ║ lines║ │ round│",
        "├──────┼──────┤ ╠══════╬══════╣ │      │",
        "│      │      │ ║      ║      ║ │      │",
        "└──────┴──────┘ ╚══════╩══════╝ ╰──────╯",
        "┏━━━┳━━━┓ ┍━┯━┑ ╒═╤═╕ ╓─╥─╖ ┄┄┄ ┅┅┅ ╱╲╳",
        "┣━━━╋━━━┫ ┝━┿━┥ ╞═╪═╡ ╟─╫─╢ ┈┈┈ ┉┉┉ ╲╱╳",
        "┗━━━┻━━━┛ ┕━┷━┙ ╘═╧═╛ ╙─╨─╜ ╌╌╌ ╍╍╍ ┆┇┊┋",
        "▁▂▃▄▅▆▇█ ▉▊▋▌▍▎▏ ▐▔▕ ░░▒▒▓▓██ ▀▀▄▄",
        "▖▗▘▙▚▛▜▝▞▟ \u{e0b0}\u{e0b1}\u{e0b2}\u{e0b3} \u{e0b4}\u{e0b5}\u{e0b6}\u{e0b7}",
    ]);

    let picture = PanePicture::new(px(224.0), snapshot).take();

    assert_matches_accepted("pane_box_characters", &picture);
}

#[test]
fn wide_characters_and_emoji_keep_the_columns() {
    let mut snapshot = output(&[
        "|1234567890123456789|",
        "|日本語のテキスト123|",
        "|한국어 텍스트 12345|",
        "|😀🚀🎉 emoji 👍 123|",
        "|Ωμέγα и кириллица 1|",
        "|é e",
    ]);
    let with_accent = Cell {
        character: 'e',
        combining_characters: Some("\u{301}".into()),
        ..Cell::default()
    };
    let mut accents = styled_cells("|é = ", CellStyle::default());
    accents.push(with_accent);
    accents.extend(styled_cells(" in two parts |", CellStyle::default()));
    *snapshot.output_rows.last_mut().unwrap() = row_of(accents);

    let picture = PanePicture::new(px(146.0), snapshot).take();

    assert_matches_accepted("pane_wide_characters", &picture);
}

#[test]
fn an_input_method_shows_its_text_at_the_cursor() {
    let mut snapshot = output_and_command_line(&["output above"], "echo a suggestion");
    let line = snapshot.command_line.as_mut().unwrap();
    line.cursor = Some(cursor_at(0, 5));

    let picture = PanePicture::new(px(68.0), snapshot)
        .after(|pane, window, cx| {
            let mut input = PaneTextInput { pane: pane.clone() };
            input.replace_and_mark_text_in_range(None, "にほん", None, window, cx);
        })
        .take();

    assert_matches_accepted("pane_input_method", &picture);
}
