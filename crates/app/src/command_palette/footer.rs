use gpui::{
    AnyElement, Div, InteractiveElement as _, IntoElement, ParentElement as _, Role, Stateful,
    StatefulInteractiveElement as _, Styled as _, div, prelude::FluentBuilder as _,
};
use omegaterm_engine::contract::project_commands::ProjectCommand;
use omegaterm_engine::contract::shortcuts::ShortcutAction;

use crate::app_zoom::sized;
use crate::application::state::Application;
use crate::window::search_popup::{KeycapLook, footer_area, hint, keycap};

use super::choice::Choice;
use super::key_labels::{enter_key_label, key_label, new_tab_key_label};
use super::project_commands::{CommandAvailability, command_availability};
use super::rows::RowContent;

const GAP: f32 = 14.0;
const ROW_GAP: f32 = 6.0;
const CAP_HEIGHT: f32 = 20.0;
const DISABLED_OPACITY: f32 = 0.45;
const ESCAPE_LABEL: &str = "esc";
const RUN_LABEL: &str = "Run";

pub(super) struct FooterButton {
    pub id: &'static str,
    pub keys: String,
    pub label: &'static str,
    pub is_enabled: bool,
    pub choice: Choice,
}

struct NewPaneButton {
    id: &'static str,
    keys: Option<String>,
    label: &'static str,
    choice: Choice,
}

#[derive(Default)]
pub(super) struct Footer {
    pub buttons: Vec<FooterButton>,
    pub reason: Option<String>,
    pub has_room_for_the_filters: bool,
}

impl Footer {
    pub fn of(content: &RowContent, application: &Application) -> Self {
        match content {
            RowContent::Agent(_) | RowContent::Pane(_) => {
                Self::with_enter("Go to pane", application)
            }
            RowContent::Action(row) => Self::of_action(row.action, application),
            RowContent::PaletteOnly(_) => Self::with_enter(RUN_LABEL, application),
            RowContent::ProjectCommand(command) => Self::of_command(command, application),
        }
    }

    fn with_enter(label: &'static str, application: &Application) -> Self {
        Self {
            buttons: vec![enter_button(label, application)],
            reason: None,
            has_room_for_the_filters: true,
        }
    }

    fn of_action(action: ShortcutAction, application: &Application) -> Self {
        let source_pane = application.pane_below_the_palette();
        let availability = application.availability_of(action, source_pane);
        Self {
            buttons: vec![FooterButton {
                is_enabled: availability.is_available(),
                ..enter_button(RUN_LABEL, application)
            }],
            reason: availability.reason().map(str::to_owned),
            has_room_for_the_filters: true,
        }
    }

    fn of_command(command: &ProjectCommand, application: &Application) -> Self {
        let Some(pane) = application.pane_below_the_palette() else {
            return Self::default();
        };
        let availability = command_availability(application, pane, command);
        let insert = enter_button("Put on command line", application);
        let platform = application.platform();
        let new_tab = NewPaneButton {
            id: "project-command-new-tab",
            keys: Some(new_tab_key_label(platform).to_owned()),
            label: "New tab",
            choice: Choice::NewTab,
        };
        let split_right = NewPaneButton {
            id: "project-command-split-right",
            keys: key_label(application, ShortcutAction::SplitRight),
            label: "Split right",
            choice: Choice::SplitRight,
        };
        let split_down = NewPaneButton {
            id: "project-command-split-down",
            keys: key_label(application, ShortcutAction::SplitDown),
            label: "Split down",
            choice: Choice::SplitDown,
        };
        let in_new_panes = [new_tab, split_right, split_down]
            .into_iter()
            .filter_map(NewPaneButton::with_its_keys)
            .filter(|_| !availability.hides_new_panes);
        let buttons = [insert].into_iter().chain(in_new_panes);
        Self {
            buttons: buttons
                .map(|button| button.enabled_with(&availability))
                .collect(),
            reason: availability.reason,
            has_room_for_the_filters: false,
        }
    }

    pub fn drawn(
        self,
        application: &Application,
        choose: impl Fn(Stateful<Div>, Choice) -> Stateful<Div>,
    ) -> AnyElement {
        let look = keycap_look(application);
        let buttons = self.buttons.into_iter().map(|button| {
            let choice = button.choice;
            let is_enabled = button.is_enabled;
            let drawn = button.drawn(&look);
            match is_enabled {
                true => choose(drawn, choice),
                false => drawn,
            }
        });
        let reason = self.reason.map(|reason| {
            div()
                .text_color(look.colours.statuses.needs_you)
                .child(reason)
        });
        let filters = self.has_room_for_the_filters.then(|| filters_hint(&look));
        let hints = line_of_hints(buttons).children(filters);
        area_with(hints, &look).children(reason).into_any_element()
    }
}

impl NewPaneButton {
    fn with_its_keys(self) -> Option<FooterButton> {
        Some(FooterButton {
            id: self.id,
            keys: self.keys?,
            label: self.label,
            is_enabled: true,
            choice: self.choice,
        })
    }
}

impl FooterButton {
    fn enabled_with(self, availability: &CommandAvailability) -> Self {
        Self {
            is_enabled: availability.allows(self.choice),
            ..self
        }
    }

    fn drawn(self, look: &KeycapLook<'_>) -> Stateful<Div> {
        let id = self.id;
        hint(keycap(self.keys, look), self.label)
            .id(id)
            .debug_selector(move || id.into())
            .role(Role::Button)
            .aria_label(self.label)
            .flex_none()
            .when(!self.is_enabled, |item| item.opacity(DISABLED_OPACITY))
            .when(self.is_enabled, |item| item.cursor_pointer())
    }
}

fn enter_button(label: &'static str, application: &Application) -> FooterButton {
    FooterButton {
        id: "palette-choose",
        keys: enter_key_label(application.platform()).to_owned(),
        label,
        is_enabled: true,
        choice: Choice::Usual,
    }
}

pub(super) fn footer_without_rows(application: &Application, has_text: bool) -> AnyElement {
    let look = keycap_look(application);
    let label = match has_text {
        true => "Clear the search",
        false => "Close",
    };
    let escape = hint(keycap(ESCAPE_LABEL, &look), label);
    let hints = line_of_hints([escape]).child(filters_hint(&look));
    area_with(hints, &look).into_any_element()
}

const fn keycap_look(application: &Application) -> KeycapLook<'_> {
    KeycapLook {
        height: CAP_HEIGHT,
        colours: application.appearance().colours(),
    }
}

fn area_with(hints: Div, look: &KeycapLook<'_>) -> Stateful<Div> {
    footer_area(look.colours)
        .id("command-palette-footer")
        .debug_selector(|| "command-palette-footer".into())
        .flex_col()
        .gap(sized(ROW_GAP))
        .child(hints)
}

fn line_of_hints(hints: impl IntoIterator<Item = impl IntoElement>) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(sized(GAP))
        .children(hints)
}

fn filters_hint(look: &KeycapLook<'_>) -> Div {
    hint(keycap("tab", look), "Filters").ml_auto()
}
