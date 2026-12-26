use std::sync::Arc;

use super::emulator::Emulator;
use crate::contract::agents::ScreenText;

#[derive(Debug, Default)]
pub struct LiveText {
    last_read: Option<ReadText>,
}

#[derive(Debug)]
struct ReadText {
    version: u64,
    text: Arc<ScreenText>,
}

impl LiveText {
    pub fn of(&mut self, emulator: &Emulator) -> Arc<ScreenText> {
        let version = emulator.version();
        let is_unchanged = |read: &&ReadText| read.version == version;
        if let Some(read) = self.last_read.as_ref().filter(is_unchanged) {
            return Arc::clone(&read.text);
        }
        let text = Arc::new(ScreenText {
            lines: emulator.live_text(),
        });
        self.last_read = Some(ReadText {
            version,
            text: Arc::clone(&text),
        });
        text
    }
}
