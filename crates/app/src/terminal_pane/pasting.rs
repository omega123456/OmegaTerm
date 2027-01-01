use gpui::Context;
use omegaterm_engine::contract::input::{Paste, PasteStyle};
use omegaterm_engine::contract::requests::{PaneRequest, SelectionRequest};
use omegaterm_engine::contract::shells::CommandLineKind;

use super::messages::PaneMessage;
use super::pane::TerminalPane;

const LINE_BREAKS: [char; 2] = ['\r', '\n'];

impl TerminalPane {
    pub fn copy(&self) {
        self.send(PaneRequest::CopySelection);
    }

    pub fn has_selection(&self) -> bool {
        self.snapshot.selection.is_some()
    }

    pub(super) fn clear_selection(&self) {
        self.send(PaneRequest::Select(SelectionRequest::Clear));
    }

    pub fn paste_from_clipboard(&self, cx: &mut Context<Self>) {
        let copied = cx.read_from_clipboard().and_then(|item| item.text());
        if let Some(text) = copied {
            self.paste_text(text, cx);
        }
    }

    pub(crate) fn paste_text(&self, text: String, cx: &mut Context<Self>) -> bool {
        if text.is_empty() {
            return false;
        }
        if self.asks_before_pasting(&text) {
            cx.emit(PaneMessage::AsksToPaste { text });
            return true;
        }
        self.paste(text, PasteStyle::KeepLines);
        true
    }

    pub fn paste(&self, text: String, style: PasteStyle) {
        self.send(PaneRequest::Paste(Paste { text, style }));
    }

    fn asks_before_pasting(&self, text: &str) -> bool {
        let warns = self.look.settings.mouse.warn_before_pasting;
        let has_bracketed_paste = self.snapshot.modes.has_bracketed_paste;
        warns && !has_bracketed_paste && !self.is_at_command_line() && has_several_lines(text)
    }

    pub(super) fn is_at_command_line(&self) -> bool {
        self.command_line == CommandLineKind::HiddenFish && !self.activity.is_running()
    }
}

fn has_several_lines(text: &str) -> bool {
    text.trim_end_matches(LINE_BREAKS).contains(LINE_BREAKS)
}
