use std::sync::Arc;

use gpui::{App, Global, Task, TextSystem, font, px};

const NARROW_LETTER: char = 'i';
const WIDE_LETTER: char = 'W';
const MEASURED_SIZE: f32 = 100.0;
const LARGEST_DIFFERENCE: f32 = 0.1;
const HIDDEN_FONT_PREFIX: char = '.';

struct MonospaceFonts(Arc<[String]>);

impl Global for MonospaceFonts {}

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
        .filter(|name| is_monospace(name, text_system))
        .collect()
}

fn is_monospace(name: &str, text_system: &TextSystem) -> bool {
    let font = text_system.resolve_font(&font(name.to_owned()));
    let width_of = |letter| {
        text_system
            .advance(font, px(MEASURED_SIZE), letter)
            .map(|advance| advance.width.as_f32())
    };
    let (Ok(narrow), Ok(wide)) = (width_of(NARROW_LETTER), width_of(WIDE_LETTER)) else {
        return false;
    };
    (narrow - wide).abs() < LARGEST_DIFFERENCE
}
