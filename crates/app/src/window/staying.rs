#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ReasonsToStay {
    pub is_pointed_at: bool,
    pub has_keyboard: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TouchOfMessage {
    Pointer(bool),
    Keyboard(bool),
}

impl ReasonsToStay {
    pub const fn after(self, touch: TouchOfMessage) -> Self {
        match touch {
            TouchOfMessage::Pointer(is_pointed_at) => Self {
                is_pointed_at,
                ..self
            },
            TouchOfMessage::Keyboard(has_keyboard) => Self {
                has_keyboard,
                ..self
            },
        }
    }

    pub const fn must_stay(self) -> bool {
        self.is_pointed_at || self.has_keyboard
    }
}
