use std::fs::OpenOptions;
use std::io::{self, ErrorKind, Write as _};
use std::path::Path;

use gpui::Context;
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::layout::OwnColours;
use omegaterm_engine::contract::remembered_state::{RememberRequest, SettingsPage};
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::{
    ColourChange, SettingChange, SettingsRequest, ThemeName,
};

use crate::appearance::theme_in_use;

use super::events::ApplicationEvent;
use super::pane_state::short_folder;
use super::state::Application;

const FIRST_INPUT_FILE: &str =
    "# Your own key bindings, abbreviations and completions for omegaTerm's command line.
# New tabs and splits use what you save here. For example:
#
# abbr --add gs git status
";

pub struct ScopedColourChange {
    pub change: ColourChange,
    pub before: Option<OwnColours>,
}

impl Application {
    pub const fn settings_page(&self) -> Option<SettingsPage> {
        self.settings_page
    }

    pub fn is_picking_colours(&self) -> bool {
        self.settings_page == Some(SettingsPage::Look)
    }

    pub fn switch_settings(&mut self, cx: &mut Context<Self>) {
        if self.settings_page.is_some() {
            self.close_settings(cx);
            return;
        }
        self.open_settings(self.remembered.last_settings_page, cx);
    }

    pub fn open_settings(&mut self, page: SettingsPage, cx: &mut Context<Self>) {
        self.settings_page = Some(page);
        if self.remembered.last_settings_page != page {
            self.remembered.last_settings_page = page;
            self.request(Request::Remember(RememberRequest::LastSettingsPage(page)));
        }
        cx.emit(ApplicationEvent::SettingsShown);
        cx.notify();
    }

    pub fn close_settings(&mut self, cx: &mut Context<Self>) {
        self.settings_page = None;
        self.give_keyboard_to_pane(cx);
        cx.notify();
    }

    pub fn pick_colour_role(&mut self, role: ColourRole, cx: &mut Context<Self>) {
        cx.emit(ApplicationEvent::ColourRolePicked(role));
    }

    pub fn theme_in_use(&self) -> ThemeName {
        theme_in_use(&self.settings, self.system_look)
    }

    pub fn change_colour(&mut self, wanted: ScopedColourChange, cx: &mut Context<Self>) {
        let ScopedColourChange { change, before } = wanted;
        let Some(before) = before else {
            self.change_settings(SettingsRequest::Change(SettingChange::Colour(change)));
            return;
        };
        self.change_settings(SettingsRequest::RememberOwnColours(before.clone()));
        let changed = with_colour(before, change);
        self.change_workspace(self.workspace.with_own_colours(changed), cx);
    }

    pub fn open_settings_file(&self) {
        if let Err(problem) = create_if_missing(&self.folders.settings_file(), "") {
            log::warn!("settings.toml can't be created: {problem}");
        }
        self.system.open_in_editor(&self.folders.settings_file());
    }

    pub fn open_input_file(&self) {
        let file = self.folders.input_fish_file();
        if let Err(problem) = create_if_missing(&file, FIRST_INPUT_FILE) {
            log::warn!("input.fish can't be created: {problem}");
        }
        self.system.open_in_editor(&file);
    }

    pub fn shown_settings_file(&self) -> String {
        short_folder(&self.folders.settings_file(), &self.home)
    }
}

fn with_colour(mut own: OwnColours, wanted: ColourChange) -> OwnColours {
    own.colours.remove(&wanted.role);
    own.colours
        .extend(wanted.colour.map(|colour| (wanted.role, colour)));
    own
}

fn create_if_missing(file: &Path, text: &str) -> io::Result<()> {
    let created = OpenOptions::new().write(true).create_new(true).open(file);
    match created {
        Ok(mut file) => file.write_all(text.as_bytes()),
        Err(problem) if problem.kind() == ErrorKind::AlreadyExists => Ok(()),
        Err(problem) => Err(problem),
    }
}
