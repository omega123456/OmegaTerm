use gpui::{
    AnyElement, App, AppContext as _, ClickEvent, Context, Div, Entity, FocusHandle,
    Focusable as _, FontWeight, Hsla, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, Render, Role, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, prelude::FluentBuilder as _,
};

use crate::app_zoom::sized;
use crate::appearance::WindowColours;
use crate::application::events::ApplicationEvent;
use crate::application::opening_agents::AgentOrder;
use crate::application::state::Application;
use crate::window::controls::{CheckboxName, SMALL_TEXT_SIZE, checkbox, main_button, text_button};
use crate::window::floating::FloatsOverWindow as _;
use crate::window::in_window::InWindow;
use crate::window::marks::{Mark, agent_mark};

use super::agent_group::{AgentGroup, GroupKey, agents_in, counted_agents};
use super::offers::{MOST_AGENTS_OPENED_BY_THEMSELVES, OfferCard, ReasonToAsk};
use super::place_picker::{PlaceChosen, PlacePicker};

const WIDTH: f32 = 336.0;
const PADDING: f32 = 12.0;
const SMALL_PADDING: f32 = 8.0;
const GAP: f32 = 8.0;
const CORNER: f32 = 8.0;
const MARK_SIZE: f32 = 24.0;
const SMALL_MARK_SIZE: f32 = 18.0;
const STATUS_MARK_SIZE: f32 = 14.0;
const MOST_NAMES: usize = 6;
const NOTE_ABOUT_ROOM: &str = "Places without room are switched off.";

pub struct AgentCard {
    application: Entity<Application>,
    picker: Entity<PlacePicker>,
    focus: FocusHandle,
    first_button: FocusHandle,
    is_always_wanted: bool,
    _subscriptions: [Subscription; 5],
}

struct Line {
    mark: Option<Div>,
    text: String,
    quiet: Option<String>,
    button: Stateful<Div>,
}

impl AgentCard {
    pub fn new(
        application: &Entity<Application>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let picker = cx.new(|cx| PlacePicker::new(application, window, cx));
        let focus = cx.focus_handle();
        let subscriptions = [
            cx.observe(application, Self::follow),
            cx.subscribe_in(application, window, |card, _, event, window, cx| {
                card.receive(event, InWindow { window, cx });
            }),
            cx.subscribe(&picker, |card, _, chosen, cx| card.open(chosen, cx)),
            cx.on_focus_in(&focus, window, |card, _, cx| card.note_keyboard(true, cx)),
            cx.on_focus_out(&focus, window, |card, _, _, cx| {
                card.note_keyboard(false, cx);
            }),
        ];
        Self {
            application: application.clone(),
            picker,
            focus,
            first_button: cx.focus_handle().tab_stop(true),
            is_always_wanted: false,
            _subscriptions: subscriptions,
        }
    }

    fn follow(&mut self, application: Entity<Application>, cx: &mut Context<Self>) {
        let shown = match application.read(cx).agent_card() {
            Some(OfferCard::Pictures { shown, .. }) => shown,
            _ => None,
        };
        if shown.is_none() {
            self.is_always_wanted = false;
        }
        self.picker.update(cx, |picker, cx| picker.show(shown, cx));
        cx.notify();
    }

    fn note_keyboard(&self, has_keyboard: bool, cx: &mut Context<Self>) {
        self.application.update(cx, |application, _| {
            application.note_keyboard_in_agent_card(has_keyboard);
        });
    }

    fn receive(&self, event: &ApplicationEvent, place: InWindow<'_, '_, Self>) {
        if *event == ApplicationEvent::KeyboardWantedInAgentCard {
            self.take_keyboard(place);
        }
    }

    fn take_keyboard(&self, place: InWindow<'_, '_, Self>) {
        let InWindow { window, cx } = place;
        let has_pictures = self.shows_pictures(cx);
        let wanted = match has_pictures {
            true => self.picker.focus_handle(cx),
            false => self.first_button.clone(),
        };
        window.focus(&wanted, cx);
    }

    fn shows_pictures(&self, cx: &App) -> bool {
        let application = self.application.read(cx);
        let was_opened = application.agent_offers().reason() != ReasonToAsk::NotOpened;
        let card = application.agent_card();
        was_opened && matches!(card, Some(OfferCard::Pictures { shown: Some(_), .. }))
    }

    fn open(&self, chosen: &PlaceChosen, cx: &mut Context<Self>) {
        let order = AgentOrder {
            group: chosen.group.clone(),
            place: chosen.place,
            is_always_wanted: self.is_always_wanted,
        };
        self.application
            .update(cx, |application, cx| application.open_agents(&order, cx));
    }

    fn close_on_escape(&self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if event.keystroke.key != "escape" {
            return;
        }
        cx.stop_propagation();
        let card = self.application.read(cx).agent_card();
        self.application.update(cx, |application, cx| match card {
            Some(OfferCard::Pictures {
                shown: Some(group), ..
            }) => application.put_agents_away(&group, cx),
            _ => application.put_all_agents_away(cx),
        });
    }

    fn colours(&self, cx: &App) -> WindowColours {
        *self.application.read(cx).appearance().colours()
    }

    fn when_clicked(
        &self,
        act: impl Fn(&mut Application, &mut Context<Application>) + 'static,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let application = self.application.clone();
        move |_, _, cx| application.update(cx, |application, cx| act(application, cx))
    }

    fn see_all(&self, colours: &WindowColours) -> Stateful<Div> {
        text_button("see-all-agents", "See all", colours)
            .track_focus(&self.first_button)
            .on_click(self.when_clicked(Application::switch_notice_list))
    }

    fn choose(&self, group: GroupKey, colours: &WindowColours) -> Stateful<Div> {
        text_button("choose-place", "Choose", colours)
            .track_focus(&self.first_button)
            .on_click(self.when_clicked(move |application, cx| {
                application.show_pictures_for(group.clone(), cx);
            }))
    }

    fn while_typing(&self, groups: &[AgentGroup], cx: &App) -> AnyElement {
        let colours = self.colours(cx);
        let mark = mark_of(groups, SMALL_MARK_SIZE, &colours);
        let line = match groups {
            [group] => Line {
                mark,
                text: format!("Open {}?", group.short_name()),
                quiet: None,
                button: self.choose(group.key.clone(), &colours),
            },
            groups => Line {
                mark,
                text: agents_from_projects(groups),
                quiet: None,
                button: self.see_all(&colours),
            },
        };
        drawn_line(line, &colours)
    }

    fn other_projects(&self, others: &[AgentGroup], cx: &App) -> Option<AnyElement> {
        let colours = self.colours(cx);
        let mark = mark_of(others, SMALL_MARK_SIZE, &colours);
        let line = match others {
            [] => return None,
            [group] => Line {
                mark,
                text: self.application.read(cx).place_of_group(&group.key).project,
                quiet: Some(counted_agents(group.agents.len())),
                button: self.choose(group.key.clone(), &colours),
            },
            groups => Line {
                mark,
                text: format!("{} projects", groups.len()),
                quiet: Some(counted_agents(agents_in(groups))),
                button: self.see_all(&colours),
            },
        };
        Some(drawn_line(line, &colours))
    }

    fn many_projects(&self, groups: &[AgentGroup], cx: &App) -> AnyElement {
        let colours = self.colours(cx);
        let waiting = groups
            .iter()
            .filter(|group| group.needs_the_person())
            .count();
        let quiet = match waiting {
            0 => "They keep running either way".into(),
            1 => "1 project needs you".into(),
            waiting => format!("{waiting} projects need you"),
        };
        let title = agents_from_projects(groups);
        let not_now = text_button("not-now", "Not now", &colours)
            .on_click(self.when_clicked(Application::put_all_agents_away));
        let see_all = main_button("see-all-agents", "See all", &colours)
            .track_focus(&self.first_button)
            .on_click(self.when_clicked(Application::switch_notice_list));
        card(title.clone(), &colours)
            .child(header(groups, Heading { title, quiet }, &colours))
            .child(buttons().child(not_now).child(see_all))
            .into_any_element()
    }

    fn not_opened(&self, group: &AgentGroup, cx: &App) -> AnyElement {
        let colours = self.colours(cx);
        let title = format!("Could not open {}", group.short_name());
        let heading = Heading {
            title: title.clone(),
            quiet: "The agent is still running.".into(),
        };
        let again = main_button("try-to-open-again", "Try again", &colours)
            .track_focus(&self.first_button)
            .on_click(self.when_clicked(Application::try_again_to_open_agents));
        card(title, &colours)
            .child(header(std::slice::from_ref(group), heading, &colours))
            .child(buttons().child(self.not_now(group, &colours)).child(again))
            .into_any_element()
    }

    fn has_places_without_room(&self, group: &AgentGroup, cx: &App) -> bool {
        let application = self.application.read(cx);
        let places = application.places_for(&group.key);
        places
            .into_iter()
            .flatten()
            .any(|place| application.preview_of_agents(group, *place).is_none())
    }

    fn not_now(&self, group: &AgentGroup, colours: &WindowColours) -> Stateful<Div> {
        let group = group.clone();
        text_button("not-now", "Not now", colours).on_click(
            self.when_clicked(move |application, cx| application.put_agents_away(&group, cx)),
        )
    }

    fn with_pictures(&self, group: &AgentGroup, cx: &Context<Self>) -> AnyElement {
        let application = self.application.read(cx);
        let reason = application.agent_offers().reason();
        if reason == ReasonToAsk::NotOpened {
            return self.not_opened(group, cx);
        }
        let colours = self.colours(cx);
        let heading = Heading {
            title: group.title(),
            quiet: application.place_of_group(&group.key).text(),
        };
        let is_one = group.agents.len() == 1;
        let names = (!is_one).then(|| names_of(group, &colours));
        let question = match is_one {
            true => "Where should it open?",
            false => "Where should they open?",
        };
        let note_about_room = self
            .has_places_without_room(group, cx)
            .then(|| note(NOTE_ABOUT_ROOM, colours.quiet));
        let always = checkbox(
            CheckboxName {
                id: "always-open-this-way",
                label: "Always open this way",
            },
            self.is_always_wanted,
            &colours,
        )
        .on_click(cx.listener(|card, is_on: &bool, _, cx| {
            card.is_always_wanted = *is_on;
            cx.notify();
        }));
        card(group.title(), &colours)
            .child(header(std::slice::from_ref(group), heading, &colours))
            .children(names)
            .child(
                div()
                    .pt(sized(SMALL_PADDING))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(question),
            )
            .child(self.picker.clone())
            .children(note_about_room)
            .child(note_for(reason, is_one, &colours))
            .child(
                buttons()
                    .justify_between()
                    .child(always)
                    .child(self.not_now(group, &colours)),
            )
            .into_any_element()
    }
}

struct Heading {
    title: String,
    quiet: String,
}

fn drawn_line(line: Line, colours: &WindowColours) -> AnyElement {
    framed(colours)
        .id("agents-in-one-line")
        .debug_selector(|| "agents-in-one-line".into())
        .role(Role::Group)
        .aria_label(line.text.clone())
        .flex()
        .items_center()
        .gap(sized(GAP))
        .px(sized(PADDING))
        .py(sized(SMALL_PADDING))
        .children(line.mark)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .child(line.text),
        )
        .children(
            line.quiet
                .map(|text| div().flex_none().text_color(colours.quiet).child(text)),
        )
        .child(line.button)
        .into_any_element()
}

fn agents_from_projects(groups: &[AgentGroup]) -> String {
    let agents = counted_agents(agents_in(groups));
    format!("{agents} from {} projects", groups.len())
}

fn framed(colours: &WindowColours) -> Div {
    div()
        .w(sized(WIDTH))
        .rounded(sized(CORNER))
        .floats_over_window(colours)
        .occlude()
}

fn card(title: impl Into<SharedString>, colours: &WindowColours) -> Stateful<Div> {
    framed(colours)
        .p(sized(PADDING))
        .id("agent-card")
        .debug_selector(|| "agent-card".into())
        .role(Role::Group)
        .aria_label(title.into())
}

fn mark_of(groups: &[AgentGroup], size: f32, colours: &WindowColours) -> Option<Div> {
    let agent = groups.first()?.agents.first()?;
    Some(agent_mark(&agent.description, size, colours))
}

fn header(groups: &[AgentGroup], heading: Heading, colours: &WindowColours) -> Div {
    div()
        .flex()
        .items_center()
        .gap(sized(GAP))
        .children(mark_of(groups, MARK_SIZE, colours))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().font_weight(FontWeight::BOLD).child(heading.title))
                .child(
                    div()
                        .truncate()
                        .text_size(sized(SMALL_TEXT_SIZE))
                        .text_color(colours.quiet)
                        .child(heading.quiet),
                ),
        )
}

pub(super) fn names_of(group: &AgentGroup, colours: &WindowColours) -> Div {
    let not_shown = group.agents.len().saturating_sub(MOST_NAMES);
    let rows = group.agents.iter().take(MOST_NAMES).map(|agent| {
        div()
            .flex()
            .items_center()
            .gap(sized(GAP))
            .child(
                Mark::plain(agent.status)
                    .drawn(colours)
                    .size(sized(STATUS_MARK_SIZE)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(agent.name.clone()),
            )
    });
    div()
        .pt(sized(SMALL_PADDING))
        .text_size(sized(SMALL_TEXT_SIZE))
        .children(rows)
        .when(not_shown > 0, |names| {
            names.child(
                div()
                    .text_color(colours.quiet)
                    .child(format!("and {not_shown} more")),
            )
        })
}

fn note_for(reason: ReasonToAsk, is_one: bool, colours: &WindowColours) -> Div {
    let text = match reason {
        ReasonToAsk::NoRoomAtTheUsualPlace => "Your usual place has no room here.".into(),
        ReasonToAsk::TooManyAtOnce => {
            format!("Only {MOST_AGENTS_OPENED_BY_THEMSELVES} agents open by themselves at a time.")
        }
        ReasonToAsk::NewAgents | ReasonToAsk::NotOpened if is_one => {
            "It keeps running either way. Find it later under the bell.".into()
        }
        ReasonToAsk::NewAgents | ReasonToAsk::NotOpened => {
            "They keep running either way. Find them later under the bell.".into()
        }
    };
    let colour = match reason {
        ReasonToAsk::NoRoomAtTheUsualPlace | ReasonToAsk::TooManyAtOnce => {
            colours.statuses.needs_you
        }
        ReasonToAsk::NewAgents | ReasonToAsk::NotOpened => colours.quiet,
    };
    note(text, colour)
}

fn note(text: impl Into<SharedString>, colour: Hsla) -> Div {
    div()
        .pt(sized(SMALL_PADDING))
        .text_size(sized(SMALL_TEXT_SIZE))
        .text_color(colour)
        .child(text.into())
}

fn buttons() -> Div {
    div()
        .flex()
        .items_center()
        .justify_end()
        .gap(sized(GAP))
        .pt(sized(SMALL_PADDING))
}

impl Render for AgentCard {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let parts = match self.application.read(cx).agent_card() {
            None => Vec::new(),
            Some(OfferCard::OneLine(groups)) => vec![self.while_typing(&groups, cx)],
            Some(OfferCard::ManyProjects(groups)) => vec![self.many_projects(&groups, cx)],
            Some(OfferCard::Pictures { shown, others }) => {
                let shown = shown.map(|group| self.with_pictures(&group, cx));
                let others = self.other_projects(&others, cx);
                others.into_iter().chain(shown).collect()
            }
        };
        div()
            .id("agents-to-open")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|card, event, _, cx| card.close_on_escape(event, cx)))
            .flex()
            .flex_col()
            .items_end()
            .gap(sized(GAP))
            .children(parts)
    }
}
