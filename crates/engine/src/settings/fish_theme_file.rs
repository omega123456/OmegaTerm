use std::fs::File;
use std::io::{self, Read as _};
use std::path::Path;

use thiserror::Error;

use crate::contract::colours::{ColourChanges, ColourPalette};

use super::fish_theme_reading::read_fish_theme;
use super::fish_theme_text::fish_theme_text;
use super::replace_file::replace_file;

const MOST_BYTES_READ: u64 = 1_048_576;

#[derive(Debug, Error)]
pub enum FishThemeProblem {
    #[error("The file can't be read. {0}.")]
    Unreadable(#[from] io::Error),
    #[error("This file has no fish colours. Choose a fish theme file.")]
    NoColours,
}

pub fn export_fish_theme(file: &Path, palette: &ColourPalette) -> io::Result<()> {
    replace_file(file, &fish_theme_text(palette))
}

pub fn import_fish_theme(
    file: &Path,
    palette: &ColourPalette,
) -> Result<ColourChanges, FishThemeProblem> {
    let mut text = String::new();
    File::open(file)?
        .take(MOST_BYTES_READ)
        .read_to_string(&mut text)?;
    let colours = read_fish_theme(&text, palette);
    if colours.is_empty() {
        return Err(FishThemeProblem::NoColours);
    }
    Ok(colours)
}
