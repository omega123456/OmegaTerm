use std::env;
use std::fs;
use std::sync::Arc;
use std::thread;

use super::{AnsweredCompletions, NumberedNames, PaneInput, PaneSession};
use crate::command_line::completions::files::{self, FilePlaces, batch_files_in, exe_files_in};
use crate::command_line::completions::git::GitCompletions;
use crate::command_line::completions::menu::{CompletionMenu, MenuMove, OpenedMenu};
use crate::command_line::completions::{FoundCompletions, TypedText};
use crate::command_line::outbox::FishMessage;
use crate::contract::input::{Key, KeyAction, KeyPress, NamedKey};
use crate::folders::BundledFolders;
use crate::shells::adapter::{CompletionQuestion, CompletionSource};
use crate::shells::cmd::BUILT_IN_COMMANDS;
use crate::shells::names::ShellNames;
use crate::shells::power_shell::{PowerShellCompletions, add_windows_variable};

const GIT_COMMANDS_FILE: &str = "git-commands.txt";
const PATH_VARIABLE: &str = "PATH";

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

impl PaneSession {
    pub(super) fn look_for_completions(&mut self, typed: TypedText) {
        if !self.completing.is_tab_the_last_key {
            return;
        }
        let before_cursor = typed.before_cursor();
        let number = self.completing.ask(typed);
        let source = self.shell.adapter.completions();
        let git_commands = Arc::clone(&self.completing.git_commands);
        let folder = self.facts.folder.clone();
        let inputs = self.setup.links.inputs.clone();
        thread::spawn(move || {
            let from_git =
                GitCompletions::from_list(&git_commands).complete(&before_cursor, &folder);
            let places = FilePlaces {
                folder: folder.clone(),
                program_folders: search_path(),
            };
            let has_files = source == CompletionSource::Files;
            let from_files = || has_files.then(|| files::complete(&before_cursor, &places));
            let _ = inputs.send(PaneInput::Completions(AnsweredCompletions {
                number,
                found: from_git.or_else(from_files),
            }));
        });
    }

    pub(super) fn take_completions(&mut self, answer: AnsweredCompletions) {
        if let Some(found) = answer.found {
            self.open_menu(answer.number, |_| found);
            return;
        }
        let Some(question) = &self.completing.question else {
            return;
        };
        if question.number == answer.number {
            self.shell.adapter.ask_for_completions(CompletionQuestion {
                number: question.number,
                text: &question.typed.text,
                cursor: question.typed.cursor,
            });
        }
    }

    pub(super) fn take_power_shell_completions(&mut self, answer: PowerShellCompletions) {
        self.open_menu(answer.number, |typed| answer.into_found(&typed.text));
    }

    fn open_menu(&mut self, number: u64, found: impl FnOnce(&TypedText) -> FoundCompletions) {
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
        self.note_change();
    }

    pub(super) fn menu_takes_key(&mut self, press: &KeyPress) -> bool {
        if self.completing.menu.is_none() || press.action == KeyAction::Release {
            return false;
        }
        if let Some(direction) = menu_move(press) {
            self.move_in_menu(direction);
            return true;
        }
        match press.key {
            Key::Named(NamedKey::Enter) => {
                self.completing.close();
                self.note_change();
                true
            }
            Key::Named(NamedKey::Escape) => {
                self.close_menu_without_choice();
                true
            }
            _ => {
                self.completing.close();
                self.note_change();
                false
            }
        }
    }

    fn move_in_menu(&mut self, direction: MenuMove) {
        let Some(menu) = &mut self.completing.menu else {
            return;
        };
        menu.move_selection(direction);
        let text = menu.shown_text();
        self.tell_fish(FishMessage::Edit(text));
        self.note_change();
    }

    fn close_menu_without_choice(&mut self) {
        let Some(menu) = self.completing.menu.take() else {
            return;
        };
        self.tell_fish(FishMessage::Edit(menu.text_without_choice()));
        self.note_change();
    }

    pub(super) fn choose_completion(&mut self, position: usize) {
        let Some(mut menu) = self.completing.menu.take() else {
            return;
        };
        menu.select(position);
        self.tell_fish(FishMessage::Edit(menu.shown_text()));
        self.note_change();
    }

    pub(super) fn know_cmd_names(&mut self) {
        let mut names = ShellNames::default();
        for command in BUILT_IN_COMMANDS {
            names.add_command(command);
        }
        for (name, value) in env::vars_os() {
            add_windows_variable(
                &mut names,
                &name.to_string_lossy(),
                &value.to_string_lossy(),
            );
        }
        self.know_windows_names(names);
    }

    pub(super) fn know_windows_names(&mut self, names: ShellNames) {
        self.last_names_number += 1;
        let number = self.last_names_number;
        let inputs = self.setup.links.inputs.clone();
        thread::spawn(move || {
            let names = names_unknown_to_fish(names);
            let _ = inputs.send(PaneInput::KnowNames(NumberedNames { number, names }));
        });
    }

    pub(super) fn know_latest_names(&mut self, names: NumberedNames) {
        if names.number == self.last_names_number {
            self.know_names(names.names);
        }
    }
}

fn names_unknown_to_fish(mut names: ShellNames) -> ShellNames {
    let folders = search_path();
    for name in folders.iter().flat_map(|folder| batch_files_in(folder)) {
        names.add_command(&name);
    }
    let programs: Vec<String> = folders
        .iter()
        .flat_map(|folder| exe_files_in(folder))
        .collect();
    names.leave_out_commands(&programs);
    names
}

fn search_path() -> Vec<std::path::PathBuf> {
    env::split_paths(&env::var_os(PATH_VARIABLE).unwrap_or_default()).collect()
}

const fn menu_move(press: &KeyPress) -> Option<MenuMove> {
    match press.key {
        Key::Named(NamedKey::Tab) if press.modifiers.shift => Some(MenuMove::Previous),
        Key::Named(NamedKey::Tab | NamedKey::Down | NamedKey::Right) => Some(MenuMove::Next),
        Key::Named(NamedKey::Up | NamedKey::Left) => Some(MenuMove::Previous),
        _ => None,
    }
}
