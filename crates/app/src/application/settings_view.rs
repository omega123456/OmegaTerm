use std::fs::OpenOptions;
use std::io::{self, ErrorKind, Write as _};
use std::path::Path;

use gpui::{App, Context};
use omegaterm_engine::contract::colour_roles::ColourRole;
use omegaterm_engine::contract::colours::ColourChanges;
use omegaterm_engine::contract::layout::{ColourOwner, OwnColours};
use omegaterm_engine::contract::remembered_state::{RememberRequest, SettingsPage};
use omegaterm_engine::contract::requests::Request;
use omegaterm_engine::contract::settings::{
    ColourChange, SettingChange, SettingsRequest, ThemeName,
};
use thiserror::Error;

use crate::appearance::theme_in_use;

use super::events::ApplicationEvent;
use super::pane_state::short_folder;
use super::shown_settings::ShownSettings;
use super::state::Application;

const FIRST_INPUT_FILE: &str =
    "# Your own key bindings, abbreviations and completions for omegaTerm's command line.
# New tabs and splits use what you save here. For example:
#
# abbr --add gs git status
";

pub enum PanelChange {
    Setting(SettingChange),
    Colour(ScopedColourChange),
}

pub struct ScopedColourChange {
    pub change: ColourChange,
    pub before: Option<OwnColours>,
    pub undo: ColourUndo,
}

pub struct ImportedColours {
    pub colours: ColourChanges,
    pub owner: Option<ColourOwner>,
}

#[derive(Debug, Error)]
#[error("Nothing was imported, because the tab or group is closed.")]
pub struct OwnerIsClosed;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ColourUndo {
    TogetherWithDragging,
    InOneStep,
}

impl ColourUndo {
    fn change_everywhere(self, change: ColourChange) -> SettingsRequest {
        let change = SettingChange::Colour(change);
        match self {
            Self::TogetherWithDragging => SettingsRequest::Change(change),
            Self::InOneStep => SettingsRequest::ChangeInOneStep(vec![change]),
        }
    }

    const fn remember(self, before: OwnColours) -> SettingsRequest {
        match self {
            Self::TogetherWithDragging => SettingsRequest::RememberOwnColours(before),
            Self::InOneStep => SettingsRequest::RememberOwnColoursInOneStep(before),
        }
    }
}

impl Application {
    pub fn settings_page(&self) -> Option<SettingsPage> {
        self.shown_settings.map(|shown| shown.page)
    }

    pub fn are_settings_arriving(&self) -> bool {
        self.shown_settings.is_some_and(ShownSettings::is_arriving)
    }

    pub fn share_of_settings_arrived(&self, cx: &App) -> f32 {
        let now = cx.background_executor().now();
        self.shown_settings
            .map_or(0.0, |shown| shown.share_arrived(now))
    }

    pub fn end_arrival_of_settings_in_time(&mut self, cx: &App) {
        let now = cx.background_executor().now();
        let must_be_in_place =
            |shown: &ShownSettings| cx.reduce_motion() || shown.has_had_time_to_arrive(now);
        if let Some(shown) = self.shown_settings.filter(must_be_in_place) {
            self.shown_settings = Some(ShownSettings::arrived(shown.page));
        }
    }

    pub fn is_picking_colours(&self) -> bool {
        self.settings_page() == Some(SettingsPage::Look)
    }

    pub fn switch_settings(&mut self, cx: &mut Context<Self>) {
        if self.shown_settings.is_some() {
            self.close_settings(cx);
            return;
        }
        self.open_settings(self.remembered.last_settings_page, cx);
    }

    pub fn open_settings(&mut self, page: SettingsPage, cx: &mut Context<Self>) {
        self.shown_settings = Some(self.settings_with_page(page, cx));
        if self.remembered.last_settings_page != page {
            self.remembered.last_settings_page = page;
            self.request(Request::Remember(RememberRequest::LastSettingsPage(page)));
        }
        cx.emit(ApplicationEvent::SettingsShown);
        cx.notify();
    }

    fn settings_with_page(&self, page: SettingsPage, cx: &App) -> ShownSettings {
        if let Some(shown) = self.shown_settings {
            return shown.with_page(page);
        }
        if cx.reduce_motion() {
            return ShownSettings::arrived(page);
        }
        ShownSettings::arriving(page, cx.background_executor().now())
    }

    pub fn close_settings(&mut self, cx: &mut Context<Self>) {
        self.shown_settings = None;
        self.give_keyboard_to_pane(cx);
        cx.notify();
    }

    pub fn pick_colour_role(&mut self, role: ColourRole, cx: &mut Context<Self>) {
        cx.emit(ApplicationEvent::ColourRolePicked(role));
    }

    pub fn theme_in_use(&self) -> ThemeName {
        theme_in_use(&self.settings, self.system_look)
    }

    pub fn make_change(&mut self, change: PanelChange, cx: &mut Context<Self>) {
        match change {
            PanelChange::Setting(change) => self.change_settings(SettingsRequest::Change(change)),
            PanelChange::Colour(change) => self.change_colour(change, cx),
        }
    }

    pub fn change_colour(&mut self, wanted: ScopedColourChange, cx: &mut Context<Self>) {
        let ScopedColourChange {
            change,
            before,
            undo,
        } = wanted;
        let Some(before) = before else {
            self.change_settings(undo.change_everywhere(change));
            return;
        };
        self.change_settings(undo.remember(before.clone()));
        let changed = with_colour(before, change);
        self.change_workspace(self.workspace.with_own_colours(changed), cx);
    }

    pub fn use_imported_colours(
        &mut self,
        imported: ImportedColours,
        cx: &mut Context<Self>,
    ) -> Result<(), OwnerIsClosed> {
        let Some(owner) = imported.owner else {
            self.change_settings(change_everywhere_to(imported.colours));
            return Ok(());
        };
        let before = self.workspace.own_colours(owner).ok_or(OwnerIsClosed)?;
        self.change_settings(ColourUndo::InOneStep.remember(before.clone()));
        let mut changed = before;
        changed.colours.extend(imported.colours);
        self.change_workspace(self.workspace.with_own_colours(changed), cx);
        Ok(())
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

fn change_everywhere_to(colours: ColourChanges) -> SettingsRequest {
    let changes = colours.into_iter().map(|(role, colour)| {
        SettingChange::Colour(ColourChange {
            role,
            colour: Some(colour),
        })
    });
    SettingsRequest::ChangeInOneStep(changes.collect())
}

fn create_if_missing(file: &Path, text: &str) -> io::Result<()> {
    let created = OpenOptions::new().write(true).create_new(true).open(file);
    match created {
        Ok(mut file) => file.write_all(text.as_bytes()),
        Err(problem) if problem.kind() == ErrorKind::AlreadyExists => Ok(()),
        Err(problem) => Err(problem),
    }
}
