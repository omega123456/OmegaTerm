use std::time::{Duration, Instant};

use alacritty_terminal::term::TermMode;

use super::PaneSession;
use super::stages::Stage;
use crate::command_line::outbox::FishMessage;
use crate::contract::input::{Key, KeyAction, KeyPress, Modifiers, NamedKey, Paste, PasteStyle};
use crate::contract::shells::Platform;
use crate::terminal::keys::{KeyEncoding, is_interrupt, option_key};
use crate::terminal::paste;

const PATIENCE_WITH_STARTING_SHELL: Duration = Duration::from_secs(2);
const LINE_BREAKS: [char; 2] = ['\r', '\n'];
const FOCUS_GAINED: &[u8] = b"\x1b[I";
const FOCUS_LOST: &[u8] = b"\x1b[O";

#[derive(Clone, Debug)]
pub enum HeldInput {
    Key(KeyPress),
    Text(String),
    Paste(String),
}

impl HeldInput {
    fn enters_a_line(&self) -> bool {
        match self {
            Self::Key(press) => press.key == Key::Named(NamedKey::Enter),
            Self::Text(text) | Self::Paste(text) => text.contains(LINE_BREAKS),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Destination {
    Fish,
    Shell,
    Held,
    Nowhere,
}

impl PaneSession {
    fn destination(&self) -> Destination {
        match &self.stage {
            Stage::Starting if self.has_lost_patience(Instant::now()) => Destination::Shell,
            Stage::Starting | Stage::Submitted(_) => Destination::Held,
            Stage::Typing => self.typing_destination(),
            Stage::Running(_) => Destination::Shell,
            Stage::Ended(_) => Destination::Nowhere,
        }
    }

    fn typing_destination(&self) -> Destination {
        match &self.fish {
            None => Destination::Shell,
            Some(fish) if fish.is_started() => Destination::Fish,
            Some(_) => Destination::Held,
        }
    }

    pub(super) fn press_key(&mut self, press: KeyPress) {
        let is_release = press.action == KeyAction::Release;
        let has_ended = matches!(self.stage, Stage::Ended(_));
        if has_ended {
            self.start_again_on_enter(&press);
            return;
        }
        if !is_release {
            self.note_special_keys(&press);
            self.show_latest_output();
        }
        self.deliver(HeldInput::Key(press));
    }

    fn note_special_keys(&mut self, press: &KeyPress) {
        let now = Instant::now();
        if is_interrupt(press) {
            self.facts.last_interrupt_key = Some(now);
        }
        if self.fish.is_none() && is_leaving_key(press) {
            self.facts.last_leaving_key = Some(now);
        }
    }

    fn start_again_on_enter(&mut self, press: &KeyPress) {
        let is_enter = press.key == Key::Named(NamedKey::Enter);
        if is_enter && press.action == KeyAction::Press {
            self.start_shell();
        }
    }

    pub(super) fn type_text(&mut self, text: String) {
        self.show_latest_output();
        let has_control_characters = text.chars().any(char::is_control);
        if has_control_characters {
            self.paste(&Paste {
                text,
                style: PasteStyle::KeepLines,
            });
            return;
        }
        self.deliver(HeldInput::Text(text));
    }

    pub(super) fn paste(&mut self, pasted: &Paste) {
        self.show_latest_output();
        self.deliver(HeldInput::Paste(paste::clean_text(pasted)));
    }

    fn deliver(&mut self, input: HeldInput) {
        match self.destination() {
            Destination::Fish => self.give_to_fish(input),
            Destination::Shell => self.give_to_shell(input),
            Destination::Held => self.held_input.push(input),
            Destination::Nowhere => {}
        }
    }

    pub(super) fn release_held_input(&mut self) {
        if self.destination() == Destination::Held {
            return;
        }
        for input in std::mem::take(&mut self.held_input) {
            self.deliver(input);
        }
    }

    fn give_to_fish(&mut self, input: HeldInput) {
        match input {
            HeldInput::Key(press) => self.press_key_in_fish(&press),
            HeldInput::Text(text) => {
                self.completing.close();
                self.press_in_fish(text.into_bytes());
            }
            HeldInput::Paste(text) => {
                self.completing.close();
                let text = paste::for_command_line(&text).into();
                self.tell_fish(FishMessage::Insert(text));
            }
        }
    }

    fn press_key_in_fish(&mut self, press: &KeyPress) {
        if self.menu_takes_key(press) {
            return;
        }
        if let Some(keys) = self.key_encoding().encode_for_fish(press) {
            self.completing.note_key(press);
            self.press_in_fish(keys);
        }
    }

    fn press_in_fish(&mut self, keys: Vec<u8>) {
        if let Some(fish) = &mut self.fish {
            fish.press(keys);
        }
    }

    fn give_to_shell(&mut self, input: HeldInput) {
        self.expect_plain_command(&input);
        let modes = self.shell.emulator.program_modes();
        let bytes = match input {
            HeldInput::Key(press) => self.key_encoding().encode(&press).unwrap_or_default(),
            HeldInput::Text(text) => text.into_bytes(),
            HeldInput::Paste(text) => {
                paste::for_program(&text, modes.has_bracketed_paste).into_bytes()
            }
        };
        self.shell.write(bytes);
        self.expect_program_change();
    }

    fn expect_plain_command(&mut self, input: &HeldInput) {
        let is_waiting = matches!(self.stage, Stage::Typing);
        if is_waiting && input.enters_a_line() {
            self.forget_program_details();
        }
    }

    fn key_encoding(&self) -> KeyEncoding {
        let options = &self.setup.options;
        KeyEncoding {
            modes: self.shell.emulator.modes(),
            platform: Platform::current(),
            option_acts_as_alt: option_key::acts_as_alt(
                options.option_key,
                options.keyboard_layout.as_ref(),
            ),
        }
    }

    pub(super) fn change_focus(&self, is_focused: bool) {
        let wants_focus = self.shell.emulator.modes().contains(TermMode::FOCUS_IN_OUT);
        if !wants_focus || self.destination() != Destination::Shell {
            return;
        }
        self.shell.write(focus_message(is_focused));
    }

    fn has_lost_patience(&self, now: Instant) -> bool {
        self.shell.started + PATIENCE_WITH_STARTING_SHELL <= now
    }

    pub(super) fn patience_ends(&self) -> Option<Instant> {
        let is_waiting = matches!(self.stage, Stage::Starting) && !self.held_input.is_empty();
        is_waiting.then(|| self.shell.started + PATIENCE_WITH_STARTING_SHELL)
    }

    pub(super) fn stop_waiting_for_shell(&mut self, now: Instant) {
        if self.patience_ends().is_some_and(|end| end <= now) {
            self.release_held_input();
        }
    }
}

const fn focus_message(is_focused: bool) -> &'static [u8] {
    if is_focused {
        return FOCUS_GAINED;
    }
    FOCUS_LOST
}

fn is_leaving_key(press: &KeyPress) -> bool {
    let only_control = Modifiers {
        control: true,
        ..Modifiers::default()
    };
    let is_control_d =
        matches!(press.key, Key::Character('d' | 'D')) && press.modifiers == only_control;
    is_control_d || press.key == Key::Named(NamedKey::Enter)
}
