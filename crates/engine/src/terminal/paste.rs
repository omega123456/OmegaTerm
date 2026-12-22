use crate::contract::input::{Paste, PasteStyle};

const PASTE_START: &str = "\x1b[200~";
const PASTE_END: &str = "\x1b[201~";
const LINE_BREAK: char = '\n';
const TAB: char = '\t';

pub fn clean_text(paste: &Paste) -> String {
    let lines = paste.text.replace("\r\n", "\n").replace('\r', "\n");
    let readable: String = lines
        .chars()
        .filter(|character| is_allowed(*character))
        .collect();
    match paste.style {
        PasteStyle::KeepLines => readable,
        PasteStyle::OneLine => on_one_line(&readable),
    }
}

fn is_allowed(character: char) -> bool {
    let is_needed = character == LINE_BREAK || character == TAB;
    is_needed || !character.is_control()
}

fn on_one_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn for_program(text: &str, has_bracketed_paste: bool) -> String {
    let typed = text.replace(LINE_BREAK, "\r");
    if !has_bracketed_paste {
        return typed;
    }
    format!("{PASTE_START}{typed}{PASTE_END}")
}

pub fn for_command_line(text: &str) -> &str {
    text.trim_end_matches(LINE_BREAK)
}
