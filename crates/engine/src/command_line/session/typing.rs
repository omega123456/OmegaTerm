use std::time::{Duration, Instant};

use alacritty_terminal::term::TermMode;

use super::PaneSession;
use super::levels::ShellLevel;
use super::remote_shell::ShellElsewhere;
use super::stages::Stage;
use crate::command_line::outbox::FishMessage;
use crate::contract::input::{Key, KeyAction, KeyPress, Modifiers, NamedKey, Paste, PasteStyle};
use crate::contract::shells::Platform;
use crate::terminal::keys::{KeyEncoding, is_control_c, is_interrupt, option_key};
use crate::terminal::paste;

const TIME_BEFORE_A_QUESTION_IS_ANSWERED: Duration = Duration::from_millis(500);
const LINE_BREAKS: [char; 2] = ['\r', '\n'];
const LINE_BREAK: char = '\n';
const ENTER_KEY: KeyPress = KeyPress {
    key: Key::Named(NamedKey::Enter),
    modifiers: Modifiers {
        control: false,
        alt: false,
        shift: false,
        command: false,
    },
    produced_text: None,
    action: KeyAction::Press,
};
const FOCUS_GAINED: &[u8] = b"\x1b[I";
const FOCUS_LOST: &[u8] = b"\x1b[O";

#[derive(Clone, Debug)]
pub enum HeldInput {
    Key(KeyPress),
    Text(String),
    Paste(String),
}

impl HeldInput {
    pub fn from_early_text(text: &str) -> Vec<Self> {
        let mut input = Vec::new();
        for line in text.split_inclusive(LINE_BREAK) {
            let typed = line.trim_end_matches(LINE_BREAK);
            input.extend((!typed.is_empty()).then(|| Self::Text(typed.into())));
            input.extend((typed != line).then_some(Self::Key(ENTER_KEY)));
        }
        input
    }

    fn submits_a_command(&self) -> bool {
        let is_key = matches!(self, Self::Key(_));
        is_key && self.enters_a_line()
    }

    fn may_submit_a_command(&self) -> bool {
        let Self::Key(press) = self else {
            return false;
        };
        let modifiers = press.modifiers;
        let is_shortcut = modifiers.control || modifiers.alt || modifiers.command;
        let presses_a_shortcut = is_shortcut && press.action != KeyAction::Release;
        presses_a_shortcut || self.submits_a_command()
    }

    fn is_control_c(&self) -> bool {
        matches!(self, Self::Key(press) if is_control_c(press))
    }

    fn enters_a_line(&self) -> bool {
        match self {
            Self::Key(press) => {
                let is_enter = press.key == Key::Named(NamedKey::Enter);
                is_enter && press.action != KeyAction::Release
            }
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

#[derive(Clone, Copy, Debug)]
pub struct CommandBeginning {
    began: Instant,
    interrupt_due: Option<Instant>,
}

impl CommandBeginning {
    pub fn now() -> Self {
        Self {
            began: Instant::now(),
            interrupt_due: None,
        }
    }

    pub const fn interrupt_due(&self) -> Option<Instant> {
        self.interrupt_due
    }

    const fn is_holding_interrupt(&self) -> bool {
        self.interrupt_due.is_some()
    }
}

impl ShellLevel {
    fn forget_lines_after(&mut self, input: &HeldInput) {
        let interrupts_shell_elsewhere = input.is_control_c() && self.elsewhere.is_some();
        if interrupts_shell_elsewhere {
            self.adapter.forget_waiting_lines();
        }
    }
}

impl PaneSession {
    fn destination(&self) -> Destination {
        let level = self.levels.current();
        match &level.stage {
            Stage::Starting if self.starting_shell_asks(Instant::now()) => Destination::Shell,
            Stage::Starting | Stage::Submitted(_) => Destination::Held,
            Stage::Typing if self.waits_for_command_elsewhere() => Destination::Held,
            Stage::Typing if self.waits_for_repeated_login() => Destination::Held,
            Stage::Typing => self.typing_destination(),
            Stage::Running(_) if level.waits_for_guarded_prompt() => Destination::Held,
            Stage::Running(_) if level.command_beginning.is_holding_interrupt() => {
                Destination::Held
            }
            Stage::Running(_) => Destination::Shell,
            Stage::Ended(_) => Destination::Nowhere,
        }
    }

    fn waits_for_command_elsewhere(&self) -> bool {
        let is_submitting = self.view.waiting_submission.is_some() || self.expects_submission;
        is_submitting && self.levels.current().elsewhere.is_some()
    }

    fn waits_for_repeated_login(&self) -> bool {
        let is_submitting = self.view.runs_when_drawn || self.expects_submission;
        let has_command_line = self.levels.current().fish.is_some();
        is_submitting && has_command_line && self.repeated_login.is_some()
    }

    fn typing_destination(&self) -> Destination {
        match &self.levels.current().fish {
            None => Destination::Shell,
            Some(fish) if fish.is_started() => Destination::Fish,
            Some(_) => Destination::Held,
        }
    }

    pub(super) fn press_key(&mut self, press: KeyPress) {
        let is_release = press.action == KeyAction::Release;
        let has_ended = matches!(self.levels.current().stage, Stage::Ended(_));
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

    pub(super) fn press_in_program(&mut self, press: &KeyPress, times: usize) {
        if self.destination() != Destination::Shell {
            return;
        }
        self.show_latest_output();
        let keys = self.key_encoding().encode(press).unwrap_or_default();
        self.shell.write(keys.repeat(times));
        self.expect_program_change();
    }

    fn note_special_keys(&mut self, press: &KeyPress) {
        let now = Instant::now();
        if is_interrupt(press) {
            self.facts.last_interrupt_key = Some(now);
        }
        if is_control_c(press) {
            self.facts.last_control_c = Some(now);
        }
        if self.levels.current().fish.is_none() && is_leaving_key(press) {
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
        let level = self.levels.current();
        let cancel_parts = input.is_control_c()
            && level.adapter.has_waiting_lines()
            && level.waits_for_guarded_prompt();
        if cancel_parts {
            self.levels.current_mut().cancel_parts_after_receipt();
            return;
        }
        match self.destination() {
            Destination::Fish => self.give_to_fish(input),
            Destination::Shell if self.interrupts_too_early(&input) => self.hold_interrupt(input),
            Destination::Shell => self.give_to_shell(input),
            Destination::Held => self.held_input.push(input),
            Destination::Nowhere => {}
        }
    }

    fn interrupts_too_early(&self, input: &HeldInput) -> bool {
        input.is_control_c() && self.control_c_works_from() > Instant::now()
    }

    fn control_c_works_from(&self) -> Instant {
        let level = self.levels.current();
        level.command_beginning.began + level.adapter.time_until_control_c_works()
    }

    fn hold_interrupt(&mut self, input: HeldInput) {
        let due = self.control_c_works_from();
        self.levels.current_mut().command_beginning.interrupt_due = Some(due);
        self.held_input.push(input);
    }

    pub(super) fn send_early_interrupt(&mut self, now: Instant) {
        let is_due = |due: Instant| due <= now;
        let beginning = &mut self.levels.current_mut().command_beginning;
        if beginning.interrupt_due.is_some_and(is_due) {
            beginning.interrupt_due = None;
            self.release_held_input();
        }
    }

    pub(super) fn forget_waiting_input(&mut self) {
        self.held_input.clear();
        self.expects_submission = false;
        self.view.waiting_submission = None;
    }

    pub(super) fn release_held_input(&mut self) {
        if self.destination() == Destination::Held {
            return;
        }
        self.offer_early_text();
        for input in std::mem::take(&mut self.held_input) {
            let submits_from_fish =
                input.submits_a_command() && self.destination() == Destination::Fish;
            self.deliver(input);
            self.expects_submission |= submits_from_fish;
        }
    }

    fn offer_early_text(&mut self) {
        let is_at_command_line = self.destination() == Destination::Fish;
        let would_be_submitted = self.held_input.iter().any(HeldInput::may_submit_a_command);
        let level = self.levels.current_mut();
        let shell = level.elsewhere.as_mut();
        let Some(early_text) = shell.and_then(ShellElsewhere::take_early_text) else {
            return;
        };
        let may_be_shown = is_at_command_line && !would_be_submitted;
        if let Some(fish) = level.fish.as_mut().filter(|_| may_be_shown) {
            early_text.insert_into(fish);
        }
    }

    fn give_to_fish(&mut self, input: HeldInput) {
        match input {
            HeldInput::Key(press) => self.press_key_in_fish(&press),
            HeldInput::Text(text) => {
                self.levels.current_mut().completing.close();
                self.press_in_fish(text.into_bytes());
            }
            HeldInput::Paste(text) => {
                self.levels.current_mut().completing.close();
                let text = paste::for_command_line(&text).into();
                self.levels
                    .current_mut()
                    .tell_fish(FishMessage::Insert(text));
            }
        }
    }

    fn press_key_in_fish(&mut self, press: &KeyPress) {
        if self.menu_takes_key(press) {
            return;
        }
        if let Some(keys) = self.key_encoding().encode_for_fish(press) {
            self.levels.current_mut().completing.note_key(press);
            self.press_in_fish(keys);
        }
    }

    fn press_in_fish(&mut self, keys: Vec<u8>) {
        if let Some(fish) = &mut self.levels.current_mut().fish {
            fish.press(keys);
        }
    }

    fn give_to_shell(&mut self, input: HeldInput) {
        self.expect_plain_command(&input);
        self.levels.current_mut().forget_lines_after(&input);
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
        let is_waiting = matches!(self.levels.current().stage, Stage::Typing);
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

    fn starting_shell_asks(&self, now: Instant) -> bool {
        let is_line_open = !self.shell.emulator.is_cursor_at_line_start();
        let is_answered = self
            .question_is_answered_from()
            .is_some_and(|answered| answered <= now);
        is_line_open && is_answered
    }

    fn question_is_answered_from(&self) -> Option<Instant> {
        let began = self.levels.current().questions_answered_from()?;
        Some(began + TIME_BEFORE_A_QUESTION_IS_ANSWERED)
    }

    pub(super) fn answer_due(&self) -> Option<Instant> {
        let is_shell_starting = matches!(self.levels.current().stage, Stage::Starting);
        let is_starting = is_shell_starting && !self.held_input.is_empty();
        let is_line_open = !self.shell.emulator.is_cursor_at_line_start();
        self.question_is_answered_from()
            .filter(|_| is_starting && is_line_open)
    }

    pub(super) fn answer_starting_shell(&mut self, now: Instant) {
        if self.answer_due().is_some_and(|due| due <= now) {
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
