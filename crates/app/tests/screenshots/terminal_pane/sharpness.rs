use std::cell::Cell;
use std::rc::Rc;

use gpui::{Pixels, px};
use image::{RgbaImage, imageops};
use omegaterm_app::app_zoom::AppZoom;
use omegaterm_app::terminal_pane::cell_metrics::CellMetrics;
use omegaterm_engine::contract::settings::LookSettings;
use omegaterm_engine::contract::snapshot::{CellRange, GridPoint, PaneSnapshot, TextArea};

use super::pane_picture::PanePicture;
use super::snapshots::{output, output_and_command_line};
use crate::support::{USUAL_SCALE_FACTOR, assert_matches_accepted};

const ORDINARY_SCREEN: f32 = 1.0;
const SCALE_FACTORS: [f32; 2] = [ORDINARY_SCREEN, USUAL_SCALE_FACTOR];
const EQUAL_LETTERS: &str = "llllllllllllllllllllllllllllll";
const FONT_SIZE_BETWEEN_PIXELS: f64 = 14.5;

struct RowOfLetters {
    picture: RgbaImage,
    first_letter_left: u32,
    cell_width: u32,
}

fn look_at(app_zoom: u16) -> LookSettings {
    LookSettings {
        app_zoom,
        font_size: FONT_SIZE_BETWEEN_PIXELS,
        ..LookSettings::default()
    }
}

fn whole_pixels(length: Pixels, scale_factor: f32) -> u32 {
    let device_pixels = length * scale_factor;
    let rounded = px(device_pixels.as_f32().round());
    assert!(
        (device_pixels - rounded).abs() < px(0.01),
        "{length} is between two pixels at scale {scale_factor}"
    );
    u32::try_from(usize::from(rounded)).unwrap()
}

fn row_of_letters(look: LookSettings, scale_factor: f32) -> RowOfLetters {
    let measured = Rc::new(Cell::new(px(0.0)));
    let measures = Rc::clone(&measured);
    let measured_look = look.clone();
    let padding = AppZoom::of(&look).enlarge(px(f32::from(look.pane_padding)));
    let picture = PanePicture::new(px(44.0), output(&[EQUAL_LETTERS]))
        .with_look(look)
        .at_scale_factor(scale_factor)
        .after(move |_, window, _| {
            window.set_scale_factor(scale_factor);
            measures.set(CellMetrics::measure(&measured_look, window).width);
        })
        .take();
    let left = padding.as_f32() * scale_factor;
    RowOfLetters {
        picture,
        first_letter_left: u32::try_from(usize::from(px(left.round()))).unwrap(),
        cell_width: whole_pixels(measured.get(), scale_factor),
    }
}

impl RowOfLetters {
    fn letter(&self, column: u32) -> RgbaImage {
        let left = self.first_letter_left + column * self.cell_width;
        let height = self.picture.height();
        imageops::crop_imm(&self.picture, left, 0, self.cell_width, height).to_image()
    }
}

#[test]
fn equal_letters_look_equal_along_a_row_at_every_zoom() {
    let letters = u32::try_from(EQUAL_LETTERS.len()).unwrap();
    for scale_factor in SCALE_FACTORS {
        for app_zoom in LookSettings::APP_ZOOM_STEPS {
            let row = row_of_letters(look_at(app_zoom), scale_factor);
            let usual_letter = row.letter(1);
            let differing = (2..letters - 1).find(|&column| row.letter(column) != usual_letter);
            assert_eq!(differing, None, "zoom {app_zoom} at scale {scale_factor}");
        }
    }
}

fn every_kind_of_content() -> PaneSnapshot {
    let point = |column| GridPoint {
        area: TextArea::Output,
        visible_row: 1,
        column,
    };
    PaneSnapshot {
        selection: Some(CellRange {
            first: point(4),
            last: point(9),
        }),
        ..output_and_command_line(
            &[
                "┌────────┬──────┐ -> => != illicit million",
                "│ thin   │ line │ The likely cause",
                "├────────┼──────┤ 日本語 and 😀 keep",
                "│▁▂▃▄▅▆▇█│░▒▓██ │ their columns",
                "└────────┴──────┘ |1234567890123456|",
            ],
            "echo a command",
        )
    }
}

fn assert_content_matches(name: &str, scale_factor: f32) {
    let picture = PanePicture::new(px(170.0), every_kind_of_content())
        .with_look(look_at(115))
        .at_scale_factor(scale_factor)
        .take();

    assert_matches_accepted(name, &picture);
}

#[test]
fn everything_stays_in_its_column_between_two_whole_font_sizes() {
    assert_content_matches("pane-at-115-percent", USUAL_SCALE_FACTOR);
}

#[test]
fn everything_stays_in_its_column_on_an_ordinary_screen() {
    assert_content_matches("pane-on-an-ordinary-screen", ORDINARY_SCREEN);
}
