use std::fs;
use std::sync::Arc;
use std::thread;

use super::PaneSession;
use super::levels::{Answer, ShellLevel};
use crate::command_line::completions::files::{self, FilePlaces};
use crate::command_line::completions::git::GitCompletions;
use crate::command_line::completions::menu::{CompletionMenu, MenuMove, OpenedMenu};
use crate::command_line::completions::{FoundCompletions, TypedText};
use crate::command_line::outbox::FishMessage;
use crate::contract::input::{Key, KeyAction, KeyPress, NamedKey};
use crate::folders::BundledFolders;
use crate::shells::adapter::{CompletionQuestion, CompletionSource};
use crate::shells::power_shell::PowerShellCompletions;

const GIT_COMMANDS_FILE: &str = "git-commands.txt";

#[derive(Clone, Debug)]
pub struct AnsweredCompletions {
    pub number: u64,
    pub found: Option<FoundCompletions>,
}

pub struct CompletionState {
    git_commands: Arc<str>,
    is_tab_the_last_key: bool,
    question: Option<Question>,
    menu: Option<CompletionMenu>,
    last_number: u64,
}

struct Question {
    number: u64,
    typed: TypedText,
}

impl CompletionState {
    pub fn new(bundled: &BundledFolders) -> Self {
        let git_commands = fs::read_to_string(bundled.assets().join(GIT_COMMANDS_FILE));
        Self {
            git_commands: git_commands.unwrap_or_default().into(),
            is_tab_the_last_key: false,
            question: None,
            menu: None,
            last_number: 0,
        }
    }

    pub const fn menu(&self) -> Option<&CompletionMenu> {
        self.menu.as_ref()
    }

    pub fn note_key(&mut self, press: &KeyPress) {
        self.close();
        self.is_tab_the_last_key = press.key == Key::Named(NamedKey::Tab);
    }

    pub fn close(&mut self) {
        self.is_tab_the_last_key = false;
        self.question = None;
        self.menu = None;
    }

    pub fn git_commands(&self) -> Arc<str> {
        Arc::clone(&self.git_commands)
    }

    pub fn ask_after_tab(&mut self, typed: TypedText) -> Option<u64> {
        let is_asked = self.is_tab_the_last_key;
        is_asked.then(|| self.ask(typed))
    }

    pub fn typed_for(&self, number: u64) -> Option<&TypedText> {
        self.question
            .as_ref()
            .filter(|question| question.number == number)
            .map(|question| &question.typed)
    }

    fn ask(&mut self, typed: TypedText) -> u64 {
        self.last_number += 1;
        self.menu = None;
        self.question = Some(Question {
            number: self.last_number,
            typed,
        });
        self.last_number
    }

    fn take_question(&mut self, number: u64) -> Option<TypedText> {
        self.question
            .take_if(|question| question.number == number)
            .map(|question| question.typed)
    }
}

impl ShellLevel {
    pub fn look_for_completions(&mut self, typed: TypedText) {
        let before_cursor = typed.before_cursor();
        let Some(number) = self.completing.ask_after_tab(typed) else {
            return;
        };
        let source = self.adapter.completions();
        let git_commands = self.completing.git_commands();
        let places = FilePlaces {
            folder: self.facts.folder.clone(),
            program_folders: self.windows_names.program_folders(),
        };
        let answers = self.answers.clone();
        thread::spawn(move || {
            let from_git =
                GitCompletions::from_list(&git_commands).complete(&before_cursor, &places.folder);
            let has_files = source == CompletionSource::Files;
            let from_files = || has_files.then(|| files::complete(&before_cursor, &places));
            answers.send(Answer::Completions(AnsweredCompletions {
                number,
                found: from_git.or_else(from_files),
            }));
        });
    }

    pub fn take_completions(&mut self, answer: AnsweredCompletions) {
        if let Some(found) = answer.found {
            self.open_menu(answer.number, |_| found);
            return;
        }
        let Some(question) = &self.completing.question else {
            return;
        };
        if question.number == answer.number {
            self.adapter.ask_for_completions(CompletionQuestion {
                number: question.number,
                text: &question.typed.text,
                cursor: question.typed.cursor,
            });
        }
    }

    pub fn take_power_shell_completions(&mut self, answer: PowerShellCompletions) {
        self.open_menu(answer.number, |typed| answer.into_found(&typed.text));
    }

    pub fn open_menu(&mut self, number: u64, found: impl FnOnce(&TypedText) -> FoundCompletions) {
        let Some(typed) = self.completing.take_question(number) else {
            return;
        };
        let found = found(&typed);
        let shown_text = match CompletionMenu::open(typed.clone(), found) {
            OpenedMenu::Nothing => return,
            OpenedMenu::OnlyChoice(text) => text,
            OpenedMenu::Menu(menu) => {
                let text = menu.shown_text();
                self.completing.menu = Some(menu);
                text
            }
        };
        if shown_text != typed {
            self.tell_fish(FishMessage::Edit(shown_text));
        }
    }

    fn close_menu_without_choice(&mut self) {
        if let Some(menu) = self.completing.menu.take() {
            self.tell_fish(FishMessage::Edit(menu.text_without_choice()));
        }
    }

    fn move_in_menu(&mut self, direction: MenuMove) {
        let Some(menu) = &mut self.completing.menu else {
            return;
        };
        menu.move_selection(direction);
        let text = menu.shown_text();
        self.tell_fish(FishMessage::Edit(text));
    }

    fn give_key_to_open_menu(&mut self, press: &KeyPress) -> bool {
        if let Some(direction) = menu_move(press) {
            self.move_in_menu(direction);
            return true;
        }
        match press.key {
            Key::Named(NamedKey::Enter) => {
                self.completing.close();
                true
            }
            Key::Named(NamedKey::Escape) => {
                self.close_menu_without_choice();
                true
            }
            _ => {
                self.completing.close();
                false
            }
        }
    }

    fn choose_completion(&mut self, position: usize) {
        if let Some(mut menu) = self.completing.menu.take() {
            menu.select(position);
            self.tell_fish(FishMessage::Edit(menu.shown_text()));
        }
    }
}

impl PaneSession {
    pub(super) fn look_for_completions(&mut self, typed: TypedText) {
        let level = self.levels.current_mut();
        if level.adapter.completions() != CompletionSource::Elsewhere {
            level.look_for_completions(typed);
            return;
        }
        level.look_elsewhere_for_completions(typed);
        self.go_on_asking();
        self.note_change();
    }

    pub(super) fn menu_takes_key(&mut self, press: &KeyPress) -> bool {
        let level = self.levels.current_mut();
        if level.completing.menu.is_none() || press.action == KeyAction::Release {
            return false;
        }
        let is_taken = level.give_key_to_open_menu(press);
        self.note_change();
        is_taken
    }

    pub(super) fn choose_completion(&mut self, position: usize) {
        self.levels.current_mut().choose_completion(position);
        self.note_change();
    }
}

const fn menu_move(press: &KeyPress) -> Option<MenuMove> {
    match press.key {
        Key::Named(NamedKey::Tab) if press.modifiers.shift => Some(MenuMove::Previous),
        Key::Named(NamedKey::Tab | NamedKey::Down | NamedKey::Right) => Some(MenuMove::Next),
        Key::Named(NamedKey::Up | NamedKey::Left) => Some(MenuMove::Previous),
        _ => None,
    }
}
