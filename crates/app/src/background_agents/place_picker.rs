use gpui::{
    AnyElement, App, Context, Div, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, Role, Stateful,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, transparent_black,
};
use omegaterm_engine::contract::background_agents::AgentPlace;

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::agent_offers::PreviewedPlace;
use crate::application::opening_agents::PlaceInWords as _;
use crate::application::state::Application;
use crate::window::click_look::{ClickLook, ReactsToClicks as _};
use crate::window::controls::{FocusOutline as _, SMALL_TEXT_SIZE};
use crate::window::in_window::InWindow;
use crate::window::revealing::ScrollsIntoView as _;

use super::agent_group::AgentGroup;
use super::place_picture::picture_of_place;

const PLACES_IN_A_ROW: usize = 4;
const GAP: f32 = 4.0;
const TILE_WIDTH: f32 = 58.0;
const TILE_PADDING: f32 = 3.0;
const TILE_CORNER: f32 = 6.0;
const QUESTION_TOP: f32 = 8.0;

#[derive(Clone, Debug, PartialEq)]
pub struct PlaceChosen {
    pub group: AgentGroup,
    pub place: AgentPlace,
}

pub struct PlacePicker {
    application: Entity<Application>,
    group: Option<AgentGroup>,
    tiles: Vec<PlaceTile>,
    current: AgentPlace,
    _application_changed: Subscription,
}

struct PlaceTile {
    place: AgentPlace,
    focus: FocusHandle,
    _keyboard: [Subscription; 2],
}

impl PlaceTile {
    fn new(place: AgentPlace, window: InWindow<'_, '_, PlacePicker>) -> Self {
        let InWindow { window, cx } = window;
        let focus = cx.focus_handle();
        let keyboard = [
            cx.on_focus(&focus, window, move |picker, _, cx| {
                picker.current = place;
                picker.preview(Some(place), cx);
                cx.notify();
            }),
            cx.on_blur(&focus, window, |picker, _, cx| picker.preview(None, cx)),
        ];
        Self {
            place,
            focus,
            _keyboard: keyboard,
        }
    }
}

impl EventEmitter<PlaceChosen> for PlacePicker {}

impl Focusable for PlacePicker {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.tile(self.current).focus.clone()
    }
}

impl PlacePicker {
    pub fn new(
        application: &Entity<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let tiles = AgentPlace::ALL
            .iter()
            .map(|place| PlaceTile::new(*place, InWindow { window, cx }));
        Self {
            application: application.clone(),
            group: None,
            tiles: tiles.collect(),
            current: AgentPlace::NewTab,
            _application_changed: cx.observe(application, |_, _, cx| cx.notify()),
        }
    }

    pub fn show(&mut self, group: Option<AgentGroup>, cx: &mut Context<Self>) {
        let key_of = |group: &Option<AgentGroup>| group.as_ref().map(|group| group.key.clone());
        let is_another = key_of(&self.group) != key_of(&group);
        let has_changed = self.group != group;
        self.group = group;
        if is_another {
            self.current = self.places(cx)[0];
        }
        if has_changed {
            cx.notify();
        }
    }

    fn tile(&self, place: AgentPlace) -> &PlaceTile {
        let position = self.tiles.iter().position(|tile| tile.place == place);
        &self.tiles[position.unwrap_or_default()]
    }

    fn places(&self, cx: &App) -> Vec<AgentPlace> {
        let rows = self.rows(cx);
        let in_tab = rows.into_iter().flatten().copied();
        in_tab.chain([AgentPlace::NewTab]).collect()
    }

    fn rows(&self, cx: &App) -> Vec<&'static [AgentPlace]> {
        let group = self.group.as_ref();
        group
            .map(|group| self.application.read(cx).places_for(&group.key))
            .unwrap_or_default()
    }

    fn preview(&self, place: Option<AgentPlace>, cx: &mut Context<Self>) {
        let previewed = self
            .group
            .as_ref()
            .zip(place)
            .map(|(group, place)| PreviewedPlace {
                group: group.key.clone(),
                place,
            });
        self.application.update(cx, |application, cx| {
            application.preview_place(previewed, cx)
        });
    }

    fn choose(&self, place: AgentPlace, cx: &mut Context<Self>) {
        if let Some(group) = self.group.clone() {
            cx.emit(PlaceChosen { group, place });
        }
    }

    fn move_with_arrows(&self, event: &KeyDownEvent, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        let places = self.places(cx);
        let count = places.len();
        let steps = match event.keystroke.key.as_str() {
            "right" => 1,
            "left" => count - 1,
            "down" => PLACES_IN_A_ROW,
            "up" => count.saturating_sub(PLACES_IN_A_ROW),
            _ => return,
        };
        let position = places.iter().position(|place| *place == self.current);
        let next = places[(position.unwrap_or_default() + steps) % count];
        cx.stop_propagation();
        window.focus(&self.tile(next).focus, cx);
    }

    fn row(&self, places: &[AgentPlace], cx: &Context<Self>) -> Div {
        div()
            .flex()
            .gap(sized(GAP))
            .children(places.iter().map(|place| self.drawn_tile(*place, cx)))
    }

    fn drawn_tile(&self, place: AgentPlace, cx: &Context<Self>) -> Stateful<Div> {
        let application = self.application.read(cx);
        let colours = *application.appearance().colours();
        let preview = self
            .group
            .as_ref()
            .and_then(|group| application.preview_of_agents(group, place));
        let has_room = preview.is_some();
        let label = place.label();
        let name = match has_room {
            true => format!("Open {}", place.words()),
            false => format!("{label}: no room for another pane"),
        };
        let focus = &self.tile(place).focus;
        let tile = div()
            .id(format!("place-{place}"))
            .debug_selector(move || format!("place-{place}"))
            .role(Role::Button)
            .aria_label(name)
            .track_focus(&focus.clone().tab_stop(place == self.current))
            .flex()
            .flex_none()
            .flex_col()
            .items_center()
            .gap(sized(TILE_PADDING))
            .w(sized(TILE_WIDTH))
            .py(sized(TILE_PADDING))
            .rounded(sized(TILE_CORNER))
            .border_1()
            .border_color(transparent_black())
            .text_size(sized(SMALL_TEXT_SIZE))
            .focus_outline(&colours)
            .scrolls_into_view()
            .child(picture_of_place(place, preview.as_ref(), &colours))
            .child(label);
        if !has_room {
            return tile.text_color(colours.quiet);
        }
        tile.reacts_to_clicks(ClickLook::button(&colours))
            .on_hover(cx.listener(move |picker, is_pointed_at: &bool, _, cx| {
                picker.preview(is_pointed_at.then_some(place), cx);
            }))
            .on_click(cx.listener(move |picker, _, _, cx| picker.choose(place, cx)))
    }

    fn rows_with_titles(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let colours = *self.application.read(cx).appearance().colours();
        let rows = self.rows(cx);
        let has_titles = rows.len() > 1;
        rows.into_iter()
            .map(|places| {
                let title = has_titles.then(|| self.title_of(places, &colours));
                div()
                    .children(title)
                    .child(self.row(places, cx))
                    .into_any_element()
            })
            .collect()
    }

    fn title_of(&self, places: &[AgentPlace], colours: &WindowColours) -> Div {
        let is_across = places == AgentPlace::ACROSS_THE_TAB;
        let starter = self
            .group
            .as_ref()
            .and_then(|group| group.agents.first())
            .map(|agent| agent.description.name.clone())
            .unwrap_or_default();
        let title = match is_across {
            true => "Across the whole tab".into(),
            false => format!("Next to {starter}"),
        };
        div()
            .py(sized(TILE_PADDING))
            .text_size(sized(SMALL_TEXT_SIZE))
            .text_color(colours.quiet)
            .child(title)
    }
}

impl Render for PlacePicker {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colours = *self.application.read(cx).appearance().colours();
        let rows = self.rows_with_titles(cx);
        let has_rows = !rows.is_empty();
        div()
            .id("places-for-agents")
            .role(Role::Toolbar)
            .aria_label("Where to open")
            .on_key_down(cx.listener(|picker, event, window, cx| {
                picker.move_with_arrows(event, InWindow { window, cx });
            }))
            .flex()
            .gap(sized(GAP))
            .pt(sized(QUESTION_TOP))
            .when(has_rows, |picker| {
                picker.child(
                    div()
                        .flex()
                        .flex_1()
                        .flex_col()
                        .gap(sized(GAP))
                        .children(rows),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .when(has_rows, |column| {
                        column
                            .pl(sized(GAP))
                            .border_l_1()
                            .border_color(colours.line)
                    })
                    .child(self.drawn_tile(AgentPlace::NewTab, cx)),
            )
    }
}
