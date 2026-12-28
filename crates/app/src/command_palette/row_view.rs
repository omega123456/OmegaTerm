use gpui::{
    AnyElement, Div, FontWeight, IntoElement as _, ParentElement as _, Stateful,
    StatefulInteractiveElement as _, Styled as _, Svg, div, prelude::FluentBuilder as _, relative,
};
use omegaterm_engine::contract::identifiers::PaneId;
use omegaterm_engine::contract::layout::TabIcon;
use omegaterm_engine::contract::project_commands::ProjectCommand;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::app_zoom::sized;
use crate::application::command_palette::PaletteOnlyAction;
use crate::application::pane_state::{PART_SEPARATOR, PaneState};
use crate::application::state::Application;
use crate::icons::tab_icon;
use crate::tab_bar::row_text::time_in_status;
use crate::window::controls::SMALL_TEXT_SIZE;
use crate::window::marks::Mark;
use crate::window::picture::{PICTURE_SLOT_WIDTH, Picture};
use crate::window::search_popup::PopupRow;

use super::action_rows::icon_of_action;
use super::agent_rows::AgentRow;
use super::key_labels::key_label;
use super::pane_rows::status_label;
use super::project_commands::{row_badge, source_tag};
use super::rows::{PaneRow, RowContent};
use super::view::PaletteStyle;

const ROW_HEIGHT: f32 = 34.0;
const AGENT_ROW_HEIGHT: f32 = 48.0;
const ROW_GAP: f32 = 10.0;
const ROW_SIDE_PADDING: f32 = 10.0;
const ROW_TOP_PADDING: f32 = 4.0;
const NAME_MAX_SHARE: f32 = 0.6;
const MONO_TEXT_SIZE: f32 = 13.0;
const ICON_SIZE: f32 = 16.0;
const MARK_SIZE: f32 = 14.0;
const STATUS_GAP: f32 = 5.0;
const DISABLED_PICTURE_OPACITY: f32 = 0.45;
const SPOKEN_SEPARATOR: &str = ", ";

pub(super) struct RowDrawing<'drawing> {
    pub application: &'drawing Application,
    pub source_pane: Option<PaneId>,
    pub style: &'drawing PaletteStyle,
}

pub(super) struct RowPlace {
    pub index: usize,
    pub is_selected: bool,
}

struct RowParts {
    picture: AnyElement,
    is_usable: bool,
    detail: String,
    end: Vec<AnyElement>,
}

impl RowParts {
    fn of_a_closed_pane() -> Self {
        Self {
            picture: picture_slot().into_any_element(),
            is_usable: false,
            detail: String::new(),
            end: Vec::new(),
        }
    }
}

impl RowDrawing<'_> {
    pub fn drawn(&self, content: &RowContent, place: &RowPlace) -> Stateful<Div> {
        let parts = self.parts_of(content);
        let look = PopupRow {
            selector: format!("palette-row-{}", place.index),
            accessible_name: self.accessible_name(content).into(),
            is_selected: place.is_selected,
        };
        let texts = self.texts_of(content, &parts);
        look.drawn(&self.style.colours)
            .when_some(self.spoken_time_in_status(content), |row, time| {
                row.aria_description(time)
            })
            .gap(sized(ROW_GAP))
            .min_h(sized(height_of(content)))
            .px(sized(ROW_SIDE_PADDING))
            .py(sized(ROW_TOP_PADDING))
            .child(parts.picture)
            .children(texts)
            .children(parts.end)
    }

    fn texts_of(&self, content: &RowContent, parts: &RowParts) -> Vec<Div> {
        let is_command = matches!(content, RowContent::ProjectCommand(_));
        let quiet = self.style.colours.quiet;
        let name = div()
            .truncate()
            .when(is_command, |text| self.in_mono(text))
            .when(parts.is_usable, |text| {
                text.font_weight(FontWeight::SEMIBOLD)
            })
            .when(!parts.is_usable, |text| text.text_color(quiet))
            .child(content.name().to_owned());
        let detail = div()
            .truncate()
            .when(is_command, |text| self.in_mono(text))
            .text_color(quiet)
            .child(parts.detail.clone());
        if matches!(content, RowContent::Agent(_)) {
            let place_line = detail.text_size(sized(SMALL_TEXT_SIZE));
            let both_lines = div().flex_1().min_w_0().child(name).child(place_line);
            return vec![both_lines];
        }
        vec![
            name.flex_none().max_w(relative(NAME_MAX_SHARE)),
            detail.flex_1().min_w_0(),
        ]
    }

    fn in_mono(&self, text: Div) -> Div {
        text.font_family(self.style.mono_font.clone())
            .text_size(sized(MONO_TEXT_SIZE))
    }

    fn parts_of(&self, content: &RowContent) -> RowParts {
        match content {
            RowContent::Agent(row) => self.agent_parts(row),
            RowContent::Pane(row) => self.pane_parts(row),
            RowContent::Action(row) => self.action_parts(row.action),
            RowContent::PaletteOnly(row) => self.palette_only_parts(&row.action),
            RowContent::ProjectCommand(command) => self.command_parts(command),
        }
    }

    fn agent_parts(&self, row: &AgentRow) -> RowParts {
        let Some(pane) = self.application.pane(row.pane) else {
            return RowParts::of_a_closed_pane();
        };
        let places = [
            Some(row.project_label.clone()),
            pane.branch.clone(),
            self.changed_files(row),
        ];
        RowParts {
            picture: Picture::of_pane(pane)
                .in_pane_slot(&self.style.colours)
                .into_any_element(),
            is_usable: true,
            detail: joined(places, PART_SEPARATOR),
            end: vec![self.status_with(pane.status().label(), pane)],
        }
    }

    fn changed_files(&self, row: &AgentRow) -> Option<String> {
        let count = self.application.known_worktree_change_count(row.pane)?;
        Some(format!("{count} changed"))
    }

    fn pane_parts(&self, row: &PaneRow) -> RowParts {
        let Some(pane) = self.application.pane(row.pane) else {
            return RowParts::of_a_closed_pane();
        };
        let status = status_label(pane).map(|label| self.status_with(label, pane));
        RowParts {
            picture: Picture::of_pane(pane)
                .in_pane_slot(&self.style.colours)
                .into_any_element(),
            is_usable: true,
            detail: pane.place(self.application.home()),
            end: status.into_iter().collect(),
        }
    }

    fn status_with(&self, label: &'static str, pane: &PaneState) -> AnyElement {
        let colours = &self.style.colours;
        let elapsed = time_in_status(pane);
        let mark = Mark::of(pane, self.application.arc_turn())
            .drawn(colours)
            .size(sized(MARK_SIZE));
        let status = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(sized(STATUS_GAP))
            .text_color(colours.status_text(pane.status()))
            .child(mark)
            .child(label);
        let time = (!elapsed.is_empty()).then(|| format!("{PART_SEPARATOR}{elapsed}"));
        self.at_the_end()
            .child(status)
            .children(time)
            .into_any_element()
    }

    fn action_parts(&self, action: ShortcutAction) -> RowParts {
        let availability = self.application.availability_of(action, self.source_pane);
        let is_usable = availability.is_available();
        let picture = self
            .icon_in_slot(icon_of_action(action))
            .when(!is_usable, |slot| slot.opacity(DISABLED_PICTURE_OPACITY));
        let keys = key_label(self.application, action);
        RowParts {
            picture: picture.into_any_element(),
            is_usable,
            detail: availability.reason().unwrap_or_default().into(),
            end: keys
                .map(|keys| self.at_the_end().child(keys).into_any_element())
                .into_iter()
                .collect(),
        }
    }

    fn palette_only_parts(&self, action: &PaletteOnlyAction) -> RowParts {
        let picture = match action {
            PaletteOnlyAction::NewTab(shell) => {
                Picture::of_shell(shell).in_pane_slot(&self.style.colours)
            }
            PaletteOnlyAction::SettingsPage(_) => {
                self.icon_in_slot(icon_of_action(ShortcutAction::Settings))
            }
        };
        RowParts {
            picture: picture.into_any_element(),
            is_usable: true,
            detail: String::new(),
            end: Vec::new(),
        }
    }

    fn command_parts(&self, command: &ProjectCommand) -> RowParts {
        let colours = &self.style.colours;
        let is_usable = command.is_safe_name;
        let subtitle = command.subtitle.clone().filter(|_| is_usable);
        let badge = row_badge(command).map(|badge| {
            self.at_the_end()
                .text_color(colours.statuses.needs_you)
                .child(badge)
                .into_any_element()
        });
        let tag = self
            .at_the_end()
            .child(source_tag(command))
            .into_any_element();
        let picture = self.icon_in_slot(tab_icon(TabIcon::Prompt));
        RowParts {
            picture: picture.into_any_element(),
            is_usable,
            detail: subtitle.unwrap_or_default(),
            end: badge.into_iter().chain([tag]).collect(),
        }
    }

    fn icon_in_slot(&self, icon: Svg) -> Div {
        let icon = icon
            .size(sized(ICON_SIZE))
            .text_color(self.style.colours.quiet);
        picture_slot().child(icon)
    }

    fn at_the_end(&self) -> Div {
        div()
            .flex()
            .flex_none()
            .items_center()
            .text_size(sized(SMALL_TEXT_SIZE))
            .text_color(self.style.colours.quiet)
    }

    pub fn accessible_name(&self, content: &RowContent) -> String {
        let details = match content {
            RowContent::Agent(row) => self.spoken_details_of_agent(row),
            RowContent::Pane(row) => self.spoken_details_of_pane(row),
            RowContent::Action(row) => self.spoken_details_of_action(row.action),
            RowContent::PaletteOnly(_) => Vec::new(),
            RowContent::ProjectCommand(command) => {
                vec![Some(command.source_label.clone()), row_badge(command)]
            }
        };
        let name = Some(content.name().to_owned());
        joined([name].into_iter().chain(details), SPOKEN_SEPARATOR)
    }

    fn spoken_time_in_status(&self, content: &RowContent) -> Option<String> {
        let pane = content
            .pane()
            .and_then(|pane| self.application.pane(pane))?;
        let elapsed = time_in_status(pane);
        (!elapsed.is_empty()).then(|| format!("Time in status: {elapsed}"))
    }

    fn spoken_details_of_agent(&self, row: &AgentRow) -> Vec<Option<String>> {
        let Some(pane) = self.application.pane(row.pane) else {
            return Vec::new();
        };
        vec![
            Some(pane.status().label().to_owned()),
            Some(pane.title()),
            Some(row.project_label.clone()),
            pane.branch.clone(),
            self.changed_files(row),
        ]
    }

    fn spoken_details_of_pane(&self, row: &PaneRow) -> Vec<Option<String>> {
        let Some(pane) = self.application.pane(row.pane) else {
            return Vec::new();
        };
        let status = status_label(pane).map(str::to_owned);
        let title = Some(pane.spoken_title()).filter(|title| !row.name.contains(title));
        let place = pane.place(self.application.home());
        vec![status, title, Some(place)]
    }

    fn spoken_details_of_action(&self, action: ShortcutAction) -> Vec<Option<String>> {
        let availability = self.application.availability_of(action, self.source_pane);
        let reason = availability.reason().map(str::to_owned);
        vec![reason, self.application.keys_text_that_acts(action)]
    }
}

const fn height_of(content: &RowContent) -> f32 {
    match content {
        RowContent::Agent(_) => AGENT_ROW_HEIGHT,
        _ => ROW_HEIGHT,
    }
}

fn joined(parts: impl IntoIterator<Item = Option<String>>, separator: &str) -> String {
    let parts: Vec<String> = parts.into_iter().flatten().collect();
    parts.join(separator)
}

fn picture_slot() -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(sized(PICTURE_SLOT_WIDTH))
}
