use gpui::{
    AnyElement, Div, FontWeight, IntoElement as _, ParentElement as _, Stateful, Styled as _, Svg,
    div, prelude::FluentBuilder as _, relative,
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
use super::key_labels::key_label;
use super::pane_rows::status_label;
use super::project_commands::{row_badge, source_tag};
use super::rows::{PaneRow, RowContent};
use super::view::PaletteStyle;

const ROW_HEIGHT: f32 = 34.0;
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

impl RowDrawing<'_> {
    pub fn drawn(&self, content: &RowContent, place: &RowPlace) -> Stateful<Div> {
        let parts = self.parts_of(content);
        let look = PopupRow {
            selector: format!("palette-row-{}", place.index),
            accessible_name: self.accessible_name(content).into(),
            is_selected: place.is_selected,
        };
        let is_command = matches!(content, RowContent::ProjectCommand(_));
        let quiet = self.style.colours.quiet;
        let name = div()
            .flex_none()
            .max_w(relative(NAME_MAX_SHARE))
            .truncate()
            .when(is_command, |text| self.in_mono(text))
            .when(parts.is_usable, |text| {
                text.font_weight(FontWeight::SEMIBOLD)
            })
            .when(!parts.is_usable, |text| text.text_color(quiet))
            .child(content.name().to_owned());
        let detail = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .when(is_command, |text| self.in_mono(text))
            .text_color(quiet)
            .child(parts.detail);
        look.drawn(&self.style.colours)
            .gap(sized(ROW_GAP))
            .min_h(sized(ROW_HEIGHT))
            .px(sized(ROW_SIDE_PADDING))
            .py(sized(ROW_TOP_PADDING))
            .child(parts.picture)
            .child(name)
            .child(detail)
            .children(parts.end)
    }

    fn in_mono(&self, text: Div) -> Div {
        text.font_family(self.style.mono_font.clone())
            .text_size(sized(MONO_TEXT_SIZE))
    }

    fn parts_of(&self, content: &RowContent) -> RowParts {
        match content {
            RowContent::Pane(row) => self.pane_parts(row),
            RowContent::Action(action) => self.action_parts(*action),
            RowContent::PaletteOnly(row) => self.palette_only_parts(&row.action),
            RowContent::ProjectCommand(command) => self.command_parts(command),
        }
    }

    fn pane_parts(&self, row: &PaneRow) -> RowParts {
        let Some(pane) = self.application.pane(row.pane) else {
            return RowParts {
                picture: picture_slot().into_any_element(),
                is_usable: false,
                detail: String::new(),
                end: Vec::new(),
            };
        };
        RowParts {
            picture: Picture::of_pane(pane)
                .in_pane_slot(&self.style.colours)
                .into_any_element(),
            is_usable: true,
            detail: pane.place(self.application.home()),
            end: self.status_of(pane).into_iter().collect(),
        }
    }

    fn status_of(&self, pane: &PaneState) -> Option<AnyElement> {
        let label = status_label(pane)?;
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
        Some(
            self.at_the_end()
                .child(status)
                .children(time)
                .into_any_element(),
        )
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
            RowContent::Pane(row) => self.spoken_details_of_pane(row),
            RowContent::Action(action) => self.spoken_details_of_action(*action),
            RowContent::PaletteOnly(_) => Vec::new(),
            RowContent::ProjectCommand(command) => {
                vec![Some(command.source_label.clone()), row_badge(command)]
            }
        };
        [Some(content.name().to_owned())]
            .into_iter()
            .chain(details)
            .flatten()
            .collect::<Vec<_>>()
            .join(SPOKEN_SEPARATOR)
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

fn picture_slot() -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(sized(PICTURE_SLOT_WIDTH))
}
