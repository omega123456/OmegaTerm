use std::io;
use std::path::Path;

use gpui::{Div, Stateful};
use omegaterm_engine::settings::colour_sections::ColourSection;

use crate::appearance::WindowColours;
use crate::settings_panel::controls::{Explanation, explanation};

pub(super) struct FishThemeOutcome {
    text: String,
    is_refusal: bool,
}

impl FishThemeOutcome {
    pub const fn refusal(text: String) -> Self {
        Self {
            text,
            is_refusal: true,
        }
    }

    const fn success(text: String) -> Self {
        Self {
            text,
            is_refusal: false,
        }
    }

    pub fn of_export(saved: &io::Result<()>, file: &Path) -> Self {
        if let Err(problem) = saved {
            return Self::refusal(format!("The file can't be saved. {problem}."));
        }
        let count = fish_colour_count();
        let name = file.file_name().unwrap_or_default().display();
        Self::success(format!("Exported {count} colours to {name}."))
    }

    pub fn of_import(count: usize) -> Self {
        let imported = match count {
            1 => "Imported 1 colour.".into(),
            _ => format!("Imported {count} colours."),
        };
        let left_out = match fish_colour_count() - count {
            0 => String::new(),
            1 => " 1 has no colour in this file and stays as it is.".into(),
            several => format!(" {several} have no colour in this file and stay as they are."),
        };
        Self::success(imported + &left_out)
    }

    pub fn drawn(&self, colours: &WindowColours) -> Stateful<Div> {
        let shown = Explanation {
            id: "fish-theme-outcome".into(),
            text: self.text.clone().into(),
            is_refusal: self.is_refusal,
        };
        explanation(shown, colours)
    }
}

fn fish_colour_count() -> usize {
    ColourSection::Fish.all_roles().len()
}
