use std::sync::Arc;

use gpui::{App, FontId, Global, Pixels, Task, TextSystem, font, px};

const NARROW_LETTER: char = 'i';
const WIDE_LETTER: char = 'W';
const MEASURED_SIZE: f32 = 100.0;
const LARGEST_DIFFERENCE: f32 = 0.1;
const HIDDEN_FONT_PREFIX: char = '.';
const TALL_LETTER: char = 'H';
const LOW_CHARACTERS: [char; 2] = ['.', '-'];
const HALF: f32 = 0.5;

struct MonospaceFonts(Arc<[String]>);

impl Global for MonospaceFonts {}

struct MeasuredFont<'fonts> {
    font: FontId,
    text_system: &'fonts TextSystem,
}

impl<'fonts> MeasuredFont<'fonts> {
    fn called(name: &str, text_system: &'fonts TextSystem) -> Self {
        Self {
            font: text_system.resolve_font(&font(name.to_owned())),
            text_system,
        }
    }

    fn width_of(&self, character: char) -> Option<f32> {
        self.text_system
            .advance(self.font, px(MEASURED_SIZE), character)
            .map(|advance| advance.width.as_f32())
            .ok()
    }

    fn height_of(&self, character: char) -> Option<Pixels> {
        self.text_system
            .typographic_bounds(self.font, px(MEASURED_SIZE), character)
            .map(|drawn| drawn.size.height)
            .ok()
    }

    fn is_monospace(&self) -> bool {
        let widths = self.width_of(NARROW_LETTER).zip(self.width_of(WIDE_LETTER));
        widths.is_some_and(|(narrow, wide)| (narrow - wide).abs() < LARGEST_DIFFERENCE)
    }

    fn has_letters_and_digits(&self) -> bool {
        let Some(tall) = self.height_of(TALL_LETTER) else {
            return false;
        };
        let half_height = tall * HALF;
        let is_drawn = |character| self.height_of(character) > Some(px(0.0));
        let is_tall = |character| self.height_of(character) > Some(half_height);
        let is_low = |character| {
            self.height_of(character)
                .is_some_and(|height| height < half_height)
        };
        ('a'..='z').all(is_drawn)
            && ('A'..='Z').all(is_tall)
            && ('0'..='9').all(is_tall)
            && LOW_CHARACTERS.into_iter().all(is_low)
    }
}

pub fn monospace_fonts(cx: &mut App) -> Task<Arc<[String]>> {
    if let Some(known) = cx.try_global::<MonospaceFonts>() {
        return Task::ready(Arc::clone(&known.0));
    }
    let text_system = Arc::clone(cx.text_system());
    let search = cx
        .background_executor()
        .spawn(async move { find_monospace_fonts(&text_system) });
    cx.spawn(async move |cx| {
        let found = search.await;
        cx.update(|cx| cx.set_global(MonospaceFonts(Arc::clone(&found))));
        found
    })
}

fn find_monospace_fonts(text_system: &TextSystem) -> Arc<[String]> {
    text_system
        .all_font_names()
        .into_iter()
        .filter(|name| !name.starts_with(HIDDEN_FONT_PREFIX))
        .filter(|name| MeasuredFont::called(name, text_system).is_monospace())
        .filter(|name| has_letters_and_digits(name, text_system))
        .collect()
}

pub fn has_letters_and_digits(name: &str, text_system: &TextSystem) -> bool {
    MeasuredFont::called(name, text_system).has_letters_and_digits()
}
