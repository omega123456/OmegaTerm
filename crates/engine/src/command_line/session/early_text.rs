use crate::command_line::hidden_fish::HiddenFish;
use crate::command_line::outbox::FishMessage;
use crate::contract::input::{Paste, PasteStyle};
use crate::terminal::messages::Message;
use crate::terminal::paste;

#[derive(Debug)]
pub struct EarlyText(String);

impl EarlyText {
    pub fn in_message(message: &Message) -> Self {
        let text = paste::clean_text(&Paste {
            text: message.values().concat(),
            style: PasteStyle::KeepLines,
        });
        Self(paste::for_command_line(&text).into())
    }

    pub fn insert_into(self, fish: &mut HiddenFish) {
        if !self.0.is_empty() {
            fish.send(FishMessage::Insert(self.0));
        }
    }
}
